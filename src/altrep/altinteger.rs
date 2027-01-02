use std::{marker::PhantomData, os::raw::c_int};

use savvy_ffi::{
    altrep::{R_altrep_data2, R_make_altinteger_class, R_set_altrep_data2},
    R_NilValue, R_xlen_t, Rboolean, Rboolean_TRUE, Rf_xlength, INTEGER, INTSXP, SEXP,
};

use super::{
    altrep_out_result, altrep_sexp_result, define_altrep_common, scalar_integer, scalar_real,
    AltrepVTable,
};
use crate::{IntegerSexp, IntoExtPtrSexp, NotAvailableValue};

pub trait AltInteger: Sized + IntoExtPtrSexp {
    /// Class name to identify the ALTREP class.
    const CLASS_NAME: &'static str;

    /// Package name to identify the ALTREP class.
    const PACKAGE_NAME: &'static str;

    /// Returns the length of the data.
    fn length(&mut self) -> usize;

    /// Returns the value of `i`-th element. Note that, it seems R handles the
    /// out-of-bound check, so you don't need to implement it here.
    fn elt(&mut self, i: usize) -> i32;

    /// Copies the specified range of the data into a new memory. This is used
    /// when the ALTREP needs to be materialized.
    ///
    /// For example, you can use `copy_from_slice()` for more efficient copying
    /// of the values.
    fn copy_to(&mut self, new: &mut [i32], offset: usize) {
        // TODO: return error
        if offset + new.len() > self.length() {
            return;
        }

        for (i, v) in new.iter_mut().enumerate() {
            *v = self.elt(i + offset);
        }
    }

    /// Return the sum of all values.
    ///
    /// This returns `f64` because the sum of `i32` might be beyond the range of `i32`.
    fn sum(&mut self, na_rm: bool) -> Option<f64> {
        let mut result = 0.0;
        for i in 0..self.length() {
            let x = self.elt(i);
            if x.is_na() {
                if na_rm {
                    continue;
                } else {
                    return None;
                }
            } else {
                result += x as f64;
            }
        }

        Some(result)
    }

    /// Return the minimum value.
    ///
    /// This returns `f64` because `min()` of an empty vector is `Inf`. Note
    /// that it's this function's responsibility to handle such cases:
    ///
    /// - `min(integer(0L))`
    /// - `min(c(NA_integer_), na.rm = TRUE)`
    fn min(&mut self, na_rm: bool) -> Option<f64> {
        let mut result = f64::INFINITY;
        for i in 0..self.length() {
            let x = self.elt(i);
            if x.is_na() {
                if na_rm {
                    continue;
                } else {
                    return None;
                }
            } else {
                result = f64::min(result, x as f64);
            }
        }

        Some(result)
    }

    /// Return the maximum value.
    ///
    /// This returns `f64` because `max()` of an empty vector is `-Inf`. Note
    /// that it's this function's responsibility to handle such cases:
    ///
    /// - `max(integer(0L))`
    /// - `max(c(NA_integer_), na.rm = TRUE)`
    fn max(&mut self, na_rm: bool) -> Option<f64> {
        let mut result = f64::NEG_INFINITY;
        for i in 0..self.length() {
            let x = self.elt(i);
            if x.is_na() {
                if na_rm {
                    continue;
                } else {
                    return None;
                }
            } else {
                result = f64::max(result, x as f64);
            }
        }

        Some(result)
    }

    /// What gets printed when `.Internal(inspect(x))` is used.
    fn inspect(&mut self, is_materialized: bool) {
        crate::io::r_print(
            &format!("{} (materialized: {is_materialized})\n", Self::CLASS_NAME),
            false,
        );
    }

    /// Converts the struct into an ALTREP object.
    fn into_altrep(self) -> crate::Result<crate::Sexp> {
        super::create_altrep_instance(self, Self::CLASS_NAME).map(crate::Sexp)
    }

    /// Extracts the reference (`&T`) of the underlying data.
    fn try_from_altrep_ref(x: &IntegerSexp) -> crate::Result<&Self> {
        super::assert_altrep_class(x.0, Self::CLASS_NAME)?;
        super::extract_ref_from_altrep(&x.0)
    }

    /// Extracts the mutable reference (`&mut T`) of the underlying data.
    fn try_from_altrep_mut(
        x: &mut IntegerSexp,
        invalidate_cache: bool,
    ) -> crate::Result<&mut Self> {
        super::assert_altrep_class(x.0, Self::CLASS_NAME)?;
        if invalidate_cache {
            unsafe { R_set_altrep_data2(x.0, R_NilValue) }
        }
        super::extract_mut_from_altrep(&mut x.0)
    }

    /// Takes the underlying data. After this operation, the external pointer is
    /// replaced with a null pointer.
    fn try_from_altrep(x: IntegerSexp) -> crate::Result<Self> {
        super::assert_altrep_class(x.0, Self::CLASS_NAME)?;
        super::extract_from_altrep(x.0)
    }
}

define_altrep_common!(AltInteger, INTSXP, INTEGER);

unsafe extern "C" fn altinteger_elt<T: AltInteger>(
    mut x: SEXP,
    i: R_xlen_t,
    out: *mut c_int,
) -> SEXP {
    crate::log::trace!("INTEGER_ELT({}, {i}) is called", T::CLASS_NAME);

    altrep_out_result(out, || {
        let self_ = super::extract_mut_from_altrep::<T>(&mut x)?;
        Ok(self_.elt(i as _) as c_int)
    })
}

unsafe extern "C" fn altinteger_sum<T: AltInteger>(mut x: SEXP, na_rm: Rboolean) -> SEXP {
    crate::log::trace!("ALTINTEGER_SUM({}) is called", T::CLASS_NAME);

    altrep_sexp_result(|| {
        let na_rm = na_rm == Rboolean_TRUE;

        let data2 = unsafe { R_altrep_data2(x) };
        let sum: f64 = if data2 != unsafe { R_NilValue } {
            let mut result = 0.0;
            let len = unsafe { Rf_xlength(data2) as usize };
            if len > 0 {
                let slice = unsafe { std::slice::from_raw_parts(INTEGER(data2), len) };
                for &v in slice {
                    if v.is_na() {
                        if na_rm {
                            continue;
                        } else {
                            return scalar_integer(i32::na());
                        }
                    } else {
                        result += v as f64;
                    }
                }
            }
            result
        } else {
            let self_ = super::extract_mut_from_altrep::<T>(&mut x)?;
            match self_.sum(na_rm) {
                Some(sum) => sum,
                None => return scalar_integer(i32::na()),
            }
        };

        maybe_int(sum)
    })
}

unsafe extern "C" fn altinteger_min<T: AltInteger>(mut x: SEXP, na_rm: Rboolean) -> SEXP {
    crate::log::trace!("ALTINTEGER_MIN({}) is called", T::CLASS_NAME);

    altrep_sexp_result(|| {
        let na_rm = na_rm == Rboolean_TRUE;

        let data2 = unsafe { R_altrep_data2(x) };
        let result = if data2 != unsafe { R_NilValue } {
            let len = unsafe { Rf_xlength(data2) as usize };
            // min(integer()) returns Inf
            if len == 0 {
                return scalar_real(f64::INFINITY);
            }
            let mut result = f64::INFINITY;
            let slice = unsafe { std::slice::from_raw_parts(INTEGER(data2), len) };
            for &v in slice {
                if v.is_na() {
                    if na_rm {
                        continue;
                    } else {
                        return scalar_integer(i32::na());
                    }
                } else {
                    result = f64::min(result, v as f64);
                }
            }
            result
        } else {
            let self_ = super::extract_mut_from_altrep::<T>(&mut x)?;
            // min(integer()) returns Inf
            if self_.length() == 0 {
                return scalar_real(f64::INFINITY);
            }
            match self_.min(na_rm) {
                Some(min) => min,
                None => return scalar_integer(i32::na()),
            }
        };

        maybe_int(result)
    })
}

unsafe extern "C" fn altinteger_max<T: AltInteger>(mut x: SEXP, na_rm: Rboolean) -> SEXP {
    crate::log::trace!("ALTINTEGER_MAX({}) is called", T::CLASS_NAME);

    altrep_sexp_result(|| {
        let na_rm = na_rm == Rboolean_TRUE;

        let data2 = unsafe { R_altrep_data2(x) };
        let result = if data2 != unsafe { R_NilValue } {
            let len = unsafe { Rf_xlength(data2) as usize };
            // max(integer()) returns -Inf
            if len == 0 {
                return scalar_real(f64::NEG_INFINITY);
            }
            let mut result = f64::NEG_INFINITY;
            let slice = unsafe { std::slice::from_raw_parts(INTEGER(data2), len) };
            for &v in slice {
                if v.is_na() {
                    if na_rm {
                        continue;
                    } else {
                        return scalar_integer(i32::na());
                    }
                } else {
                    result = f64::max(result, v as f64);
                }
            }
            result
        } else {
            let self_ = super::extract_mut_from_altrep::<T>(&mut x)?;
            // max(integer()) returns -Inf
            if self_.length() == 0 {
                return scalar_real(f64::NEG_INFINITY);
            }
            match self_.max(na_rm) {
                Some(max) => max,
                None => return scalar_integer(i32::na()),
            }
        };

        maybe_int(result)
    })
}

struct VTableHolder<T>(PhantomData<T>);

impl<T: AltInteger> VTableHolder<T> {
    const VTABLE: AltrepVTable = AltrepVTable {
        elt_int: Some(altinteger_elt::<T>),
        sum: Some(altinteger_sum::<T>),
        min: Some(altinteger_min::<T>),
        max: Some(altinteger_max::<T>),
        ..AltrepVTable::new(
            altrep_length::<T>,
            altrep_inspect::<T>,
            altrep_materialize::<T>,
        )
    };
}

#[allow(clippy::not_unsafe_ptr_arg_deref)]
pub fn register_altinteger_class<T: AltInteger>(
    dll_info: *mut crate::ffi::DllInfo,
) -> crate::error::Result<()> {
    super::register_altrep_class(
        T::CLASS_NAME,
        T::PACKAGE_NAME,
        dll_info,
        INTSXP,
        R_make_altinteger_class,
        &VTableHolder::<T>::VTABLE,
    )
}

fn maybe_int(x: f64) -> crate::Result<SEXP> {
    // Note: Why we add +1 to i32::MIN? This is a bit tricky.
    // i32::MIN is R_NaInt, so it cannot be included in the range.
    if (i32::MIN + 1) as f64 <= x && x <= i32::MAX as f64 && x.fract() == 0.0 {
        scalar_integer(x as i32)
    } else {
        scalar_real(x)
    }
}
