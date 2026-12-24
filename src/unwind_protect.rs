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
    /// The continuation token with the lowest bit set.
    tagged: SEXP,
    /// The cell in the preserved list.
    preserved: SEXP,
}

impl UnwindToken {
    /// `tagged` must be a tagged pointer returned by `unwind_protect_impl()`.
    fn new(tagged: SEXP) -> Self {
        let token = (tagged as usize & !1) as SEXP;
        Self {
            tagged,
            preserved: protect::insert_to_preserved_list(token),
        }
    }

    /// Give up the protection and return the tagged pointer. The result needs to
    /// be passed to `R_ContinueUnwind()` before any other allocation.
    pub(crate) fn into_tagged(self) -> SEXP {
        self.tagged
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

        if (res as usize & 1) == 1 {
            return Err(crate::error::Error::Aborted(UnwindToken::new(res)));
        }

        Ok(res)
    }
}
