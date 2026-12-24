use std::os::raw::c_void;

use savvy_ffi::{Rf_protect, SEXP};

use crate::protect;

extern "C" {
    fn unwind_protect_impl(
        fun: Option<unsafe extern "C" fn(data: *mut c_void) -> SEXP>,
        data: *mut c_void,
    ) -> SEXP;
}

/// A token to continue the R error (or other non-local jump) caught by
/// [`unwind_protect()`].
///
/// The token is protected from GC as long as this struct is alive. This doesn't
/// use the protection stack, because an error can outlive the scope where it's
/// raised, which would break the order of `PROTECT()` and `UNPROTECT()`.
#[derive(Debug)]
pub struct UnwindToken {
    /// The continuation token.
    inner: SEXP,
    /// The cell in the preserved list.
    preserved: SEXP,
}

impl UnwindToken {
    fn new(inner: SEXP) -> Self {
        Self {
            inner,
            preserved: protect::insert_to_preserved_list(inner),
        }
    }

    /// Move the protection to the protection stack and return the raw token.
    ///
    /// The token has to be protected until the jump, because
    /// `R_ContinueUnwind()` can run arbitrary cleanup code before it. The caller
    /// doesn't need to `UNPROTECT()` it; the jump restores the protection stack.
    pub(crate) fn into_protected(self) -> SEXP {
        // This is still in the preserved list until `self` is dropped.
        unsafe { Rf_protect(self.inner) }
    }
}

impl Drop for UnwindToken {
    fn drop(&mut self) {
        protect::release_from_preserved_list(self.preserved);
    }
}

/// Execute a function that might raise an R error, and catch the error as
/// [`Error::Aborted`](crate::error::Error::Aborted).
///
/// # Limitation
///
/// On an error, this allocates a small R object to protect the error. If this
/// allocation also fails, i.e., R has used up the memory for cons cells and
/// still cannot free it after the error, R raises an error directly from here.
/// In that case, the destructors of the caller don't run.
///
/// # Safety
///
/// This function wraps around `R_UnwindProtect()` API, which is very unsafe in
/// its nature. So, please use this with care.
pub unsafe fn unwind_protect<F>(f: F) -> crate::error::Result<SEXP>
where
    F: FnOnce() -> SEXP + Copy,
{
    unsafe {
        unsafe extern "C" fn do_call<F>(data: *mut c_void) -> SEXP
        where
            F: FnOnce() -> SEXP + Copy,
        {
            unsafe {
                let data = data as *const ();
                let f: &F = &*(data as *const F);
                f()
            }
        }

        let do_call_ptr = std::mem::transmute::<
            *const (),
            Option<unsafe extern "C" fn(*mut c_void) -> SEXP>,
        >(do_call::<F> as *const ());
        let actual_fn_ptr = std::mem::transmute::<*const F, *mut c_void>(&f as *const F);
        let res: SEXP = unwind_protect_impl(do_call_ptr, actual_fn_ptr);

        // If the lowest bit is set, it's the token, not the result.
        if (res as usize & 1) == 1 {
            let token = (res as usize & !1) as SEXP;
            return Err(crate::error::Error::Aborted(UnwindToken::new(token)));
        }

        Ok(res)
    }
}
