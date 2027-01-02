use savvy_ffi::{LOGICAL_ELT, RAW_ELT};

use crate::{IntegerSexp, LogicalSexp, RawSexp, RealSexp, Sexp};

use super::{na::NotAvailableValue, utils::string_elt_to_str};

macro_rules! impl_try_from_scalar {
    ($scalar_ty: ty, $sexp_ty: ty) => {
        impl TryFrom<Sexp> for $scalar_ty {
            type Error = crate::error::Error;

            fn try_from(value: Sexp) -> crate::error::Result<Self> {
                let value = <$sexp_ty>::try_from(value)?;
                if value.len() != 1 {
                    return Err(crate::error::Error::NotScalar);
                }

                let result = value.iter().next().unwrap();

                if result.is_na() {
                    return Err(crate::error::Error::NotScalar);
                }

                Ok(result.clone())
            }
        }
    };
}

impl_try_from_scalar!(i32, IntegerSexp);
impl_try_from_scalar!(f64, RealSexp);

// Unlike the other scalars, `&str` is not copied from the SEXP. So, this needs
// to borrow the `Sexp`, not to consume it, in order to tie the lifetime.
impl<'a> TryFrom<&'a Sexp> for &'a str {
    type Error = crate::error::Error;

    fn try_from(value: &'a Sexp) -> crate::error::Result<Self> {
        value.assert_string()?;
        if unsafe { savvy_ffi::Rf_xlength(value.0) } != 1 {
            return Err(crate::error::Error::NotScalar);
        }

        let result = unsafe { string_elt_to_str(&value.0, 0) };
        if result.is_na() {
            return Err(crate::error::Error::NotScalar);
        }

        Ok(result)
    }
}

// bool doesn't have na() method, so define manually.
impl TryFrom<Sexp> for bool {
    type Error = crate::error::Error;

    fn try_from(value: Sexp) -> crate::error::Result<Self> {
        let value = <LogicalSexp>::try_from(value)?;
        if value.len() != 1 {
            return Err(crate::error::Error::NotScalar);
        }

        let result_int = unsafe { LOGICAL_ELT(value.0, 0) };
        if result_int.is_na() {
            return Err(crate::error::Error::NotScalar);
        }

        Ok(result_int == 1)
    }
}

// raw doesn't have na() method, so define manually.
impl TryFrom<Sexp> for u8 {
    type Error = crate::error::Error;

    fn try_from(value: Sexp) -> crate::error::Result<Self> {
        let value = <RawSexp>::try_from(value)?;
        if value.len() != 1 {
            return Err(crate::error::Error::NotScalar);
        }

        Ok(unsafe { RAW_ELT(value.0, 0) })
    }
}

#[cfg(feature = "savvy-test")]
mod test {
    use crate::{NotAvailableValue, OwnedIntegerSexp, OwnedStringSexp, Sexp};

    #[test]
    fn test_str_from_sexp() -> crate::Result<()> {
        let owned = OwnedStringSexp::try_from_scalar("foo")?;
        let x = Sexp(owned.inner());
        assert_eq!(<&str>::try_from(&x)?, "foo");

        // The same restrictions as the other scalars
        let owned = OwnedStringSexp::try_from_slice(["foo", "bar"])?;
        assert!(<&str>::try_from(&Sexp(owned.inner())).is_err());
        let owned = OwnedStringSexp::try_from_scalar(<&str>::na())?;
        assert!(<&str>::try_from(&Sexp(owned.inner())).is_err());
        let owned = OwnedIntegerSexp::try_from_scalar(1)?;
        assert!(<&str>::try_from(&Sexp(owned.inner())).is_err());

        Ok(())
    }

    #[test]
    fn test_string_attributes() -> crate::Result<()> {
        let mut x = OwnedIntegerSexp::try_from_slice([1, 2])?;
        assert_eq!(x.get_names(), None);
        x.set_names(["a", <&str>::na()])?;
        x.set_class(["foo", "bar"])?;
        assert_eq!(x.get_names(), Some(vec!["a", <&str>::na()]));
        assert!(x.get_names().unwrap()[1].is_na());
        assert_eq!(x.get_class(), Some(vec!["foo", "bar"]));

        Ok(())
    }
}
