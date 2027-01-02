use savvy_ffi::{R_NilValue, Rf_cons, Rf_eval, Rf_lcons, SETCDR, SET_TAG, SEXP};

use crate::{
    protect::{self, local_protect},
    unwind_protect, EvalResult, ListSexp,
};

use super::{utils::str_to_symsxp, Sexp};

/// An external SEXP of a function.
pub struct FunctionSexp(pub SEXP);

/// A pairlist for function arguments
pub struct FunctionArgs {
    head: SEXP,
    tail: SEXP,
    token: SEXP,
    len: usize,
}

impl FunctionArgs {
    /// Returns the raw SEXP.
    #[inline]
    pub fn inner(&self) -> SEXP {
        self.head
    }

    /// Returns the length of the SEXP.
    pub fn len(&self) -> usize {
        self.len
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        let nil = unsafe { R_NilValue };

        Self {
            head: nil,
            tail: nil,
            token: nil,
            len: 0,
        }
    }

    pub fn add<K, V, E>(&mut self, arg_name: K, arg_value: V) -> crate::error::Result<()>
    where
        K: AsRef<str>,
        V: TryInto<Sexp, Error = E>,
        E: Into<crate::error::Error>,
    {
        // Set the arg value
        #[allow(clippy::question_mark)]
        let v: Sexp = match arg_value.try_into() {
            Ok(sexp) => sexp,
            Err(e) => return Err(e.into()),
        };

        // Protect `v` across `str_to_symsxp()` and `Rf_cons()`, which may
        // trigger GC.
        let _v_guard = local_protect(v.0);

        // Convert the arg name before mutating `self` so that a failure leaves
        // `self` unchanged.
        let sym = str_to_symsxp(arg_name)?;

        unsafe {
            let cell = unwind_protect(|| Rf_cons(v.0, R_NilValue))?;

            if self.len == 0 {
                // `insert_to_preserved_list()` protects `cell` while
                // allocating its preserved-list node.
                let token = protect::insert_to_preserved_list(cell);
                self.head = cell;
                self.tail = cell;
                self.token = token;
            } else {
                SETCDR(self.tail, cell);
                self.tail = cell;
            }

            if let Some(sym) = sym {
                SET_TAG(self.tail, sym);
            }
        }

        self.len += 1;

        Ok(())
    }

    pub fn from_list<L: Into<ListSexp>>(list: L) -> crate::error::Result<Self> {
        let list: ListSexp = list.into();
        let mut args = Self::new();
        for (k, v) in list.iter() {
            args.add(k, v)?;
        }
        Ok(args)
    }
}

impl Drop for FunctionArgs {
    fn drop(&mut self) {
        protect::release_from_preserved_list(self.token);
    }
}

impl FunctionSexp {
    /// Returns the raw SEXP.
    #[inline]
    pub fn inner(&self) -> savvy_ffi::SEXP {
        self.0
    }

    /// Execute an R function and get the result.
    ///
    /// # Protection
    ///
    /// The result is protected as long as it's wrapped in `EvalResult`. If you
    /// extract the raw result from it, it's your responsibility to protect it
    /// properly. In other words, you should never do it if you don't understand
    /// how R's protection mechanism works.
    pub fn call(&self, args: FunctionArgs) -> crate::error::Result<EvalResult> {
        unsafe {
            let call = unwind_protect(|| Rf_lcons(self.inner(), args.inner()))?;

            let _call_guard = local_protect(call);

            // Note: here, probably the environment doesn't matter at all
            // because the first argument is the function, which preserves the
            // releated environments, itself.
            let res = unwind_protect(|| Rf_eval(call, savvy_ffi::R_GlobalEnv))?;
            let token = protect::insert_to_preserved_list(res);

            Ok(EvalResult { inner: res, token })
        }
    }
}

// conversions from/to FunctionSexp ***************

impl TryFrom<Sexp> for FunctionSexp {
    type Error = crate::error::Error;

    fn try_from(value: Sexp) -> crate::error::Result<Self> {
        value.assert_function()?;
        Ok(Self(value.0))
    }
}

impl From<FunctionSexp> for Sexp {
    fn from(value: FunctionSexp) -> Self {
        Self(value.inner())
    }
}

impl From<FunctionSexp> for crate::error::Result<Sexp> {
    fn from(value: FunctionSexp) -> Self {
        Ok(<Sexp>::from(value))
    }
}

#[cfg(feature = "savvy-test")]
mod test {
    #[test]
    fn test_function_args() -> crate::Result<()> {
        use crate::{eval_parse_text, FunctionArgs, FunctionSexp, ListSexp, Sexp};

        let list_eval = eval_parse_text("base::list")?;
        let list_fn = FunctionSexp::try_from(Sexp(list_eval.inner()))?;

        // Empty args
        let args = FunctionArgs::new();
        assert!(args.is_empty());
        assert_eq!(args.len(), 0);
        let res = list_fn.call(args)?;
        assert_eq!(ListSexp::try_from(Sexp(res.inner()))?.len(), 0);

        // Adding valid args and rejecting an invalid arg name without corrupting state
        let mut args = FunctionArgs::new();
        args.add("a", 1_i32)?;
        assert!(args.add("bad\0name", 2_i32).is_err());
        assert_eq!(args.len(), 1);
        args.add("b", "foo")?;
        assert_eq!(args.len(), 2);

        let res = list_fn.call(args)?;
        let list = ListSexp::try_from(Sexp(res.inner()))?;
        assert_eq!(list.len(), 2);
        assert_eq!(list.names_iter().collect::<Vec<_>>(), vec!["a", "b"]);

        Ok(())
    }
}
