use std::os::raw::c_void;

use savvy_ffi::SEXP;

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

    /// Give up the protection and return the raw token. The result needs to be
    /// passed to `R_ContinueUnwind()` before any other allocation.
    pub(crate) fn into_inner(self) -> SEXP {
        self.inner
    }
}

impl Drop for UnwindToken {
    fn drop(&mut self) {
        protect::release_from_preserved_list(self.preserved);
    }
}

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
