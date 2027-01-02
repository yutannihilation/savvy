use std::marker::PhantomData;

use savvy_ffi::{
    altrep::{R_altrep_data2, R_make_altreal_class, R_set_altrep_data2},
    R_NilValue, R_xlen_t, Rboolean, Rboolean_TRUE, Rf_xlength, REAL, REALSXP, SEXP,
};

use super::{
    altrep_out_result, altrep_sexp_result, define_altrep_common, scalar_real, AltrepVTable,
};
use crate::{IntoExtPtrSexp, NotAvailableValue, RealSexp};

pub trait AltReal: Sized + IntoExtPtrSexp {
    /// Class name to identify the ALTREP class.
    const CLASS_NAME: &'static str;

    /// Package name to identify the ALTREP class.
    const PACKAGE_NAME: &'static str;

    /// Returns the length of the data.
    fn length(&mut self) -> usize;

    /// Returns the value of `i`-th element. Note that, it seems R handles the
    /// out-of-bound check, so you don't need to implement it here.
    fn elt(&mut self, i: usize) -> f64;

    /// Copies the specified range of the data into a new memory. This is used
    /// when the ALTREP needs to be materialized.
    ///
    /// For example, you can use `copy_from_slice()` for more efficient copying
    /// of the values.
    fn copy_to(&mut self, new: &mut [f64], offset: usize) {
        // TODO: return error
        if offset + new.len() > self.length() {
            return;
        }

        for (i, v) in new.iter_mut().enumerate() {
            *v = self.elt(i + offset);
        }
    }

    /// Return the sum of all values.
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
                result += x;
            }
        }

        Some(result)
    }

    /// Return the minimum value.
    ///
    /// Note that `min()` of an empty vector is `Inf`; it's this function's responsibility to handle such cases:
    ///
    /// - `min(numeric(0L))`
    /// - `min(c(NA_real_), na.rm = TRUE)`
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
                result = f64::min(result, x);
            }
        }

        Some(result)
    }

    /// Return the maximum value.
    ///
    /// Note that `max()` of an empty vector is `-Inf`; it's this function's responsibility to handle such cases:
    ///
    /// - `max(numeric(0L))`
    /// - `max(c(NA_real_), na.rm = TRUE)`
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
                result = f64::max(result, x);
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
    fn try_from_altrep_ref(x: &RealSexp) -> crate::Result<&Self> {
        super::assert_altrep_class(x.0, Self::CLASS_NAME)?;
        super::extract_ref_from_altrep(&x.0)
    }

    /// Extracts the mutable reference (`&mut T`) of the underlying data.
    fn try_from_altrep_mut(x: &mut RealSexp, invalidate_cache: bool) -> crate::Result<&mut Self> {
        super::assert_altrep_class(x.0, Self::CLASS_NAME)?;
        if invalidate_cache {
            unsafe { R_set_altrep_data2(x.0, R_NilValue) }
        }
        super::extract_mut_from_altrep(&mut x.0)
    }

    /// Takes the underlying data. After this operation, the external pointer is
    /// replaced with a null pointer.
    fn try_from_altrep(x: RealSexp) -> crate::Result<Self> {
        super::assert_altrep_class(x.0, Self::CLASS_NAME)?;
        super::extract_from_altrep(x.0)
    }
}

define_altrep_common!(AltReal, REALSXP, REAL);

unsafe extern "C" fn altreal_elt<T: AltReal>(mut x: SEXP, i: R_xlen_t, out: *mut f64) -> SEXP {
    crate::log::trace!("REAL_ELT({}, {i}) is called", T::CLASS_NAME);

    altrep_out_result(out, || {
        let self_ = super::extract_mut_from_altrep::<T>(&mut x)?;
        Ok(self_.elt(i as _))
    })
}

unsafe extern "C" fn altreal_sum<T: AltReal>(mut x: SEXP, na_rm: Rboolean) -> SEXP {
    crate::log::trace!("ALTREAL_SUM({}) is called", T::CLASS_NAME);

    altrep_sexp_result(|| {
        let na_rm = na_rm == Rboolean_TRUE;

        let data2 = unsafe { R_altrep_data2(x) };
        let sum: f64 = if data2 != unsafe { R_NilValue } {
            let mut result = 0.0;
            let len = unsafe { Rf_xlength(data2) as usize };
            if len > 0 {
                let slice = unsafe { std::slice::from_raw_parts(REAL(data2), len) };
                for &v in slice {
                    if v.is_na() {
                        if na_rm {
                            continue;
                        } else {
                            return scalar_real(f64::na());
                        }
                    } else {
                        result += v;
                    }
                }
            }
            result
        } else {
            let self_ = super::extract_mut_from_altrep::<T>(&mut x)?;
            match self_.sum(na_rm) {
                Some(sum) => sum,
                None => return scalar_real(f64::na()),
            }
        };

        scalar_real(sum)
    })
}

unsafe extern "C" fn altreal_min<T: AltReal>(mut x: SEXP, na_rm: Rboolean) -> SEXP {
    crate::log::trace!("ALTREAL_MIN({}) is called", T::CLASS_NAME);

    altrep_sexp_result(|| {
        let na_rm = na_rm == Rboolean_TRUE;

        let data2 = unsafe { R_altrep_data2(x) };
        let result = if data2 != unsafe { R_NilValue } {
            let len = unsafe { Rf_xlength(data2) as usize };
            // min(numeric()) returns Inf
            if len == 0 {
                return scalar_real(f64::INFINITY);
            }
            let mut result = f64::INFINITY;
            let slice = unsafe { std::slice::from_raw_parts(REAL(data2), len) };
            for &v in slice {
                if v.is_na() {
                    if na_rm {
                        continue;
                    } else {
                        return scalar_real(f64::na());
                    }
                } else {
                    result = f64::min(result, v);
                }
            }
            result
        } else {
            let self_ = super::extract_mut_from_altrep::<T>(&mut x)?;
            // min(numeric()) returns Inf
            if self_.length() == 0 {
                return scalar_real(f64::INFINITY);
            }
            match self_.min(na_rm) {
                Some(min) => min,
                None => return scalar_real(f64::na()),
            }
        };

        scalar_real(result)
    })
}

unsafe extern "C" fn altreal_max<T: AltReal>(mut x: SEXP, na_rm: Rboolean) -> SEXP {
    crate::log::trace!("ALTREAL_MAX({}) is called", T::CLASS_NAME);

    altrep_sexp_result(|| {
        let na_rm = na_rm == Rboolean_TRUE;

        let data2 = unsafe { R_altrep_data2(x) };
        let result = if data2 != unsafe { R_NilValue } {
            let len = unsafe { Rf_xlength(data2) as usize };
            // max(numeric()) returns -Inf
            if len == 0 {
                return scalar_real(f64::NEG_INFINITY);
            }
            let mut result = f64::NEG_INFINITY;
            let slice = unsafe { std::slice::from_raw_parts(REAL(data2), len) };
            for &v in slice {
                if v.is_na() {
                    if na_rm {
                        continue;
                    } else {
                        return scalar_real(f64::na());
                    }
                } else {
                    result = f64::max(result, v);
                }
            }
            result
        } else {
            let self_ = super::extract_mut_from_altrep::<T>(&mut x)?;
            // max(numeric()) returns -Inf
            if self_.length() == 0 {
                return scalar_real(f64::NEG_INFINITY);
            }
            match self_.max(na_rm) {
                Some(max) => max,
                None => return scalar_real(f64::na()),
            }
        };

        scalar_real(result)
    })
}

struct VTableHolder<T>(PhantomData<T>);

impl<T: AltReal> VTableHolder<T> {
    const VTABLE: AltrepVTable = AltrepVTable {
        elt_real: Some(altreal_elt::<T>),
        sum: Some(altreal_sum::<T>),
        min: Some(altreal_min::<T>),
        max: Some(altreal_max::<T>),
        ..AltrepVTable::new(
            altrep_length::<T>,
            altrep_inspect::<T>,
            altrep_materialize::<T>,
        )
    };
}

#[allow(clippy::not_unsafe_ptr_arg_deref)]
pub fn register_altreal_class<T: AltReal>(
    dll_info: *mut crate::ffi::DllInfo,
) -> crate::error::Result<()> {
    super::register_altrep_class(
        T::CLASS_NAME,
        T::PACKAGE_NAME,
        dll_info,
        REALSXP,
        R_make_altreal_class,
        &VTableHolder::<T>::VTABLE,
    )
}
