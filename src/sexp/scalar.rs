use savvy_ffi::{LOGICAL_ELT, RAW_ELT};

use crate::{IntegerSexp, LogicalSexp, RawSexp, RealSexp, Sexp};

use super::na::NotAvailableValue;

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

impl<'a> TryFrom<&'a Sexp> for &'a str {
    type Error = crate::error::Error;

    fn try_from(value: &'a Sexp) -> crate::error::Result<Self> {
        value.assert_string()?;
        if unsafe { savvy_ffi::Rf_xlength(value.0) } != 1 {
            return Err(crate::error::Error::NotScalar);
        }

        let e = unsafe { savvy_ffi::STRING_ELT(value.0, 0) };
        if e == unsafe { savvy_ffi::R_NaString } {
            return Err(crate::error::Error::NotScalar);
        }

        Ok(unsafe { super::utils::charsxp_to_str(e) })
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
    use crate::{OwnedIntegerSexp, OwnedStringSexp, Sexp};

    #[test]
    fn test_try_from_str() -> crate::Result<()> {
        let s = OwnedStringSexp::try_from_scalar("hello")?;
        let sexp: Sexp = s.as_read_only().into();
        let val = <&str>::try_from(&sexp)?;
        assert_eq!(val, "hello");

        // non-scalar (length 2) fails
        let s2 = OwnedStringSexp::try_from_slice(["a", "b"])?;
        let sexp2: Sexp = s2.as_read_only().into();
        assert!(<&str>::try_from(&sexp2).is_err());

        // NA fails
        let mut s_na = OwnedStringSexp::new(1)?;
        s_na.set_na(0)?;
        let sexp_na: Sexp = s_na.as_read_only().into();
        assert!(<&str>::try_from(&sexp_na).is_err());

        // wrong type fails
        let i = OwnedIntegerSexp::try_from_scalar(1)?;
        let sexp_int: Sexp = i.as_read_only().into();
        assert!(<&str>::try_from(&sexp_int).is_err());

        Ok(())
    }
}
