use std::marker::PhantomData;

use savvy_ffi::{
    altrep::{R_make_altraw_class, R_set_altrep_data2},
    R_NilValue, R_xlen_t, RAWSXP, SEXP,
};

use super::{altrep_out_result, define_altrep_common, AltrepVTable};
use crate::{IntoExtPtrSexp, RawSexp};

pub trait AltRaw: Sized + IntoExtPtrSexp {
    /// Class name to identify the ALTREP class.
    const CLASS_NAME: &'static str;

    /// Package name to identify the ALTREP class.
    const PACKAGE_NAME: &'static str;

    /// Returns the length of the data.
    fn length(&mut self) -> usize;

    /// Returns the value of `i`-th element. Note that, it seems R handles the
    /// out-of-bound check, so you don't need to implement it here.
    fn elt(&mut self, i: usize) -> u8;

    /// Copies the specified range of the data into a new memory. This is used
    /// when the ALTREP needs to be materialized.
    ///
    /// For example, you can use `copy_from_slice()` for more efficient copying
    /// of the values.
    fn copy_to(&mut self, new: &mut [u8], offset: usize) {
        // TODO: return error
        if offset + new.len() > self.length() {
            return;
        }

        for (i, v) in new.iter_mut().enumerate() {
            *v = self.elt(i + offset);
        }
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
    fn try_from_altrep_ref(x: &RawSexp) -> crate::Result<&Self> {
        super::assert_altrep_class(x.0, Self::CLASS_NAME)?;
        super::extract_ref_from_altrep(&x.0)
    }

    /// Extracts the mutable reference (`&mut T`) of the underlying data.
    fn try_from_altrep_mut(x: &mut RawSexp, invalidate_cache: bool) -> crate::Result<&mut Self> {
        super::assert_altrep_class(x.0, Self::CLASS_NAME)?;
        if invalidate_cache {
            unsafe { R_set_altrep_data2(x.0, R_NilValue) }
        }
        super::extract_mut_from_altrep(&mut x.0)
    }

    /// Takes the underlying data. After this operation, the external pointer is
    /// replaced with a null pointer.
    fn try_from_altrep(x: RawSexp) -> crate::Result<Self> {
        super::assert_altrep_class(x.0, Self::CLASS_NAME)?;
        super::extract_from_altrep(x.0)
    }
}

define_altrep_common!(AltRaw, RAWSXP, RAW);

unsafe extern "C" fn altraw_elt<T: AltRaw>(mut x: SEXP, i: R_xlen_t, out: *mut u8) -> SEXP {
    crate::log::trace!("RAW_ELT({}, {i}) is called", T::CLASS_NAME);

    altrep_out_result(out, || {
        let self_ = super::extract_mut_from_altrep::<T>(&mut x)?;
        Ok(self_.elt(i as _))
    })
}

struct VTableHolder<T>(PhantomData<T>);

impl<T: AltRaw> VTableHolder<T> {
    const VTABLE: AltrepVTable = AltrepVTable {
        elt_raw: Some(altraw_elt::<T>),
        ..AltrepVTable::new(
            altrep_length::<T>,
            altrep_inspect::<T>,
            altrep_materialize::<T>,
        )
    };
}

#[allow(clippy::not_unsafe_ptr_arg_deref)]
pub fn register_altraw_class<T: AltRaw>(
    dll_info: *mut crate::ffi::DllInfo,
) -> crate::error::Result<()> {
    super::register_altrep_class(
        T::CLASS_NAME,
        T::PACKAGE_NAME,
        dll_info,
        RAWSXP,
        R_make_altraw_class,
        &VTableHolder::<T>::VTABLE,
    )
}
