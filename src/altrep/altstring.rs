use std::marker::PhantomData;

use savvy_ffi::{
    altrep::{R_make_altstring_class, R_set_altrep_data2},
    R_NilValue, R_xlen_t, SET_STRING_ELT, SEXP, STRSXP,
};

use super::{altrep_sexp_result, define_altrep_common, AltrepVTable};
use crate::{protect::local_protect, IntoExtPtrSexp, StringSexp};

pub trait AltString: Sized + IntoExtPtrSexp {
    /// Class name to identify the ALTREP class.
    const CLASS_NAME: &'static str;

    /// Package name to identify the ALTREP class.
    const PACKAGE_NAME: &'static str;

    /// Returns the length of the data.
    fn length(&mut self) -> usize;

    /// Returns the value of `i`-th element. Note that, it seems R handles the
    /// out-of-bound check, so you don't need to implement it here.
    fn elt(&mut self, i: usize) -> &str;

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
    fn try_from_altrep_ref(x: &StringSexp) -> crate::Result<&Self> {
        super::assert_altrep_class(x.0, Self::CLASS_NAME)?;
        super::extract_ref_from_altrep(&x.0)
    }

    /// Extracts the mutable reference (`&mut T`) of the underlying data.
    fn try_from_altrep_mut(x: &mut StringSexp, invalidate_cache: bool) -> crate::Result<&mut Self> {
        super::assert_altrep_class(x.0, Self::CLASS_NAME)?;
        if invalidate_cache {
            unsafe { R_set_altrep_data2(x.0, R_NilValue) }
        }
        super::extract_mut_from_altrep(&mut x.0)
    }

    /// Takes the underlying data. After this operation, the external pointer is
    /// replaced with a null pointer.
    fn try_from_altrep(x: StringSexp) -> crate::Result<Self> {
        super::assert_altrep_class(x.0, Self::CLASS_NAME)?;
        super::extract_from_altrep(x.0)
    }
}

define_altrep_common!(AltString);

unsafe extern "C" fn altrep_materialize<T: AltString>(mut x: SEXP) -> SEXP {
    altrep_sexp_result(|| {
        let self_ = super::extract_mut_from_altrep::<T>(&mut x)?;
        let len = self_.length();

        let new = crate::alloc_vector(STRSXP, len)?;
        let _new_guard = local_protect(new);

        for i in 0..len {
            let charsxp = unsafe { crate::sexp::utils::str_to_charsxp(self_.elt(i)) }?;
            unsafe { SET_STRING_ELT(new, i as _, charsxp) };
        }

        crate::log::debug!("A {} object is materialized", T::CLASS_NAME);

        // Cache the materialized data in data2.
        unsafe { R_set_altrep_data2(x, new) };

        Ok(new)
    })
}

unsafe extern "C" fn altstring_elt<T: AltString>(mut x: SEXP, i: R_xlen_t) -> SEXP {
    crate::log::trace!("STRING_ELT({}, {i}) is called", T::CLASS_NAME);

    altrep_sexp_result(|| {
        let self_ = super::extract_mut_from_altrep::<T>(&mut x)?;
        unsafe { crate::sexp::utils::str_to_charsxp(self_.elt(i as _)) }
    })
}

struct VTableHolder<T>(PhantomData<T>);

impl<T: AltString> VTableHolder<T> {
    const VTABLE: AltrepVTable = AltrepVTable {
        elt_sexp: Some(altstring_elt::<T>),
        ..AltrepVTable::new(
            altrep_length::<T>,
            altrep_inspect::<T>,
            altrep_materialize::<T>,
        )
    };
}

#[allow(clippy::not_unsafe_ptr_arg_deref)]
pub fn register_altstring_class<T: AltString>(
    dll_info: *mut crate::ffi::DllInfo,
) -> crate::error::Result<()> {
    super::register_altrep_class(
        T::CLASS_NAME,
        T::PACKAGE_NAME,
        dll_info,
        STRSXP,
        R_make_altstring_class,
        &VTableHolder::<T>::VTABLE,
    )
}
