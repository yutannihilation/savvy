mod altinteger;
mod altlist;
mod altlogical;
mod altraw;
mod altreal;
mod altstring;

pub use altinteger::*;
pub use altlist::*;
pub use altlogical::*;
pub use altraw::*;
pub use altreal::*;
pub use altstring::*;

use std::{
    cell::Cell,
    collections::HashMap,
    ffi::CString,
    os::raw::{c_char, c_int, c_void},
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex, OnceLock,
    },
};

use savvy_ffi::{
    altrep::{
        R_altrep_class_name, R_altrep_class_package, R_altrep_class_t, R_altrep_data1,
        R_altrep_inherits, R_new_altrep, R_set_altrep_data2, ALTREP, MARK_NOT_MUTABLE,
    },
    DllInfo, R_MakeExternalPtr, R_NilValue, R_PreserveObject, R_SetExternalPtrTag, R_xlen_t,
    Rboolean, Rboolean_TRUE, PRINTNAME, SEXP, SEXPTYPE,
};

use crate::{protect::local_protect, savvy_err, sexp::utils::charsxp_to_str, IntoExtPtrSexp};

// Must stay in sync with `savvy_altrep_vtable_t` in `src/altrep_wrapper.c`.
#[repr(C)]
pub(crate) struct AltrepVTable {
    pub length: unsafe extern "C" fn(x: SEXP, out: *mut R_xlen_t) -> SEXP,
    pub inspect:
        unsafe extern "C" fn(x: SEXP, is_materialized: Rboolean, out: *mut Rboolean) -> SEXP,
    pub materialize: unsafe extern "C" fn(x: SEXP) -> SEXP,

    pub elt_int: Option<unsafe extern "C" fn(x: SEXP, i: R_xlen_t, out: *mut c_int) -> SEXP>,
    pub elt_real: Option<unsafe extern "C" fn(x: SEXP, i: R_xlen_t, out: *mut f64) -> SEXP>,
    pub elt_raw: Option<unsafe extern "C" fn(x: SEXP, i: R_xlen_t, out: *mut u8) -> SEXP>,
    pub elt_sexp: Option<unsafe extern "C" fn(x: SEXP, i: R_xlen_t) -> SEXP>,

    pub sum: Option<unsafe extern "C" fn(x: SEXP, na_rm: Rboolean) -> SEXP>,
    pub min: Option<unsafe extern "C" fn(x: SEXP, na_rm: Rboolean) -> SEXP>,
    pub max: Option<unsafe extern "C" fn(x: SEXP, na_rm: Rboolean) -> SEXP>,
}

impl AltrepVTable {
    pub(crate) const fn new(
        length: unsafe extern "C" fn(x: SEXP, out: *mut R_xlen_t) -> SEXP,
        inspect: unsafe extern "C" fn(
            x: SEXP,
            is_materialized: Rboolean,
            out: *mut Rboolean,
        ) -> SEXP,
        materialize: unsafe extern "C" fn(x: SEXP) -> SEXP,
    ) -> Self {
        Self {
            length,
            inspect,
            materialize,
            elt_int: None,
            elt_real: None,
            elt_raw: None,
            elt_sexp: None,
            sum: None,
            min: None,
            max: None,
        }
    }
}

extern "C" {
    fn savvy_register_altrep_methods(cls: R_altrep_class_t, kind: SEXPTYPE);
}

macro_rules! define_altrep_common {
    ($trait:ident) => {
        unsafe extern "C" fn altrep_length<T: $trait>(
            mut x: savvy_ffi::SEXP,
            out: *mut savvy_ffi::R_xlen_t,
        ) -> savvy_ffi::SEXP {
            super::altrep_out_result(out, || {
                let self_ = super::extract_mut_from_altrep::<T>(&mut x)?;
                Ok(self_.length() as savvy_ffi::R_xlen_t)
            })
        }

        unsafe extern "C" fn altrep_inspect<T: $trait>(
            mut x: savvy_ffi::SEXP,
            is_materialized: savvy_ffi::Rboolean,
            out: *mut savvy_ffi::Rboolean,
        ) -> savvy_ffi::SEXP {
            super::altrep_out_result(out, || {
                let self_ = super::extract_mut_from_altrep::<T>(&mut x)?;
                self_.inspect(is_materialized == savvy_ffi::Rboolean_TRUE);
                Ok(savvy_ffi::Rboolean_TRUE)
            })
        }
    };
    ($trait:ident, $sexptype:ident, $accessor:ident) => {
        define_altrep_common!($trait);

        unsafe extern "C" fn altrep_materialize<T: $trait>(
            mut x: savvy_ffi::SEXP,
        ) -> savvy_ffi::SEXP {
            super::altrep_sexp_result(|| {
                let self_ = super::extract_mut_from_altrep::<T>(&mut x)?;
                let len = self_.length();

                let new = crate::alloc_vector(savvy_ffi::$sexptype, len)?;
                let _new_guard = crate::protect::local_protect(new);

                if len == 0 {
                    self_.copy_to(&mut [], 0);
                } else {
                    self_.copy_to(
                        unsafe { std::slice::from_raw_parts_mut(savvy_ffi::$accessor(new), len) },
                        0,
                    );
                }

                crate::log::debug!("A {} object is materialized", T::CLASS_NAME);
                unsafe { savvy_ffi::altrep::R_set_altrep_data2(x, new) };

                Ok(new)
            })
        }
    };
}
pub(crate) use define_altrep_common;

struct AltrepClassEntry {
    class_t: R_altrep_class_t,
    vtable_sexp: SEXP,
}

// Safety: R is single-threaded and these SEXPs are only accessed on the R main thread.
unsafe impl Send for AltrepClassEntry {}
unsafe impl Sync for AltrepClassEntry {}

/// This stores the ALTREP class objects and their vtable external pointers.
static ALTREP_CLASS_CATALOGUE: OnceLock<Mutex<HashMap<&'static str, AltrepClassEntry>>> =
    OnceLock::new();

pub(crate) fn create_altrep_instance<T: IntoExtPtrSexp>(
    x: T,
    class_name: &'static str,
) -> crate::Result<SEXP> {
    let (class, vtable_sexp) = {
        let catalogue_mutex = ALTREP_CLASS_CATALOGUE.get().ok_or(crate::Error::new(
            "ALTREP_CLASS_CATALOGUE is not initialized",
        ))?;
        let catalogue = catalogue_mutex.lock()?;
        let entry = catalogue
            .get(class_name)
            .ok_or(crate::Error::new("Failed to get the ALTREP class"))?;
        (entry.class_t, entry.vtable_sexp)
    };

    let sexp = x.into_external_pointer().0;
    let _sexp_guard = local_protect(sexp);

    // Attach the vtable EXTPTRSXP as the tag of data1 so the C trampolines can
    // dispatch to `T` in O(1) without touching `R_ExternalPtrAddr(data1)`.
    unsafe { R_SetExternalPtrTag(sexp, vtable_sexp) };

    let altrep = unsafe { crate::unwind_protect(|| R_new_altrep(class, sexp, R_NilValue))? };
    let _altrep_guard = local_protect(altrep);

    unsafe { MARK_NOT_MUTABLE(altrep) };

    Ok(altrep)
}

fn register_altrep_class(
    class_name: &'static str,
    package_name: &'static str,
    dll_info: *mut DllInfo,
    kind: SEXPTYPE,
    make_class: unsafe extern "C" fn(
        *const c_char,
        *const c_char,
        *mut DllInfo,
    ) -> R_altrep_class_t,
    vtable: &'static AltrepVTable,
) -> crate::error::Result<()> {
    let class_name_cstr = CString::new(class_name)?;
    let package_name_cstr = CString::new(package_name)?;

    let catalogue_mutex = ALTREP_CLASS_CATALOGUE.get_or_init(|| Mutex::new(HashMap::new()));

    {
        let catalogue = catalogue_mutex.lock()?;
        if catalogue.contains_key(class_name) {
            return Err(savvy_err!(
                "[WARN] ALTREP class {class_name} is already defined. Something seems wrong."
            ));
        }
    }

    let vtable_sexp = unsafe {
        crate::unwind_protect(|| {
            R_MakeExternalPtr(
                vtable as *const AltrepVTable as *mut c_void,
                R_NilValue,
                R_NilValue,
            )
        })?
    };
    let _vtable_guard = local_protect(vtable_sexp);
    unsafe {
        crate::unwind_protect(|| {
            R_PreserveObject(vtable_sexp);
            R_NilValue
        })?
    };

    let class_t = unsafe {
        make_class(
            class_name_cstr.as_ptr(),
            package_name_cstr.as_ptr(),
            dll_info,
        )
    };
    unsafe { savvy_register_altrep_methods(class_t, kind) };

    let mut catalogue = catalogue_mutex.lock()?;
    let existing_entry = catalogue.insert(
        class_name,
        AltrepClassEntry {
            class_t,
            vtable_sexp,
        },
    );

    if existing_entry.is_some() {
        return Err(savvy_err!(
            "[WARN] ALTREP class {class_name} is already defined. Something seems wrong."
        ));
    }

    Ok(())
}

/// Returns the class name of an ALTREP object.
///
/// # Safety
/// This relies on undocumented implementation details of ALTREP, so something
/// unexpected might happen.
pub unsafe fn get_altrep_class_name(x: SEXP) -> crate::error::Result<&'static str> {
    if unsafe { ALTREP(x) } != 1 {
        return Err(savvy_err!("Not an ALTREP"));
    }

    let class_name_symbol = unsafe { R_altrep_class_name(x) };
    // Safety: `class_name_symbol` is a `SYMSXP` in R's global symbol table,
    // which is never garbage-collected during an R session, so its `PRINTNAME`
    // `CHARSXP` stays alive for `'static`.
    Ok(unsafe { charsxp_to_str(PRINTNAME(class_name_symbol)) })
}

/// Returns the package name of an ALTREP object.
///
/// # Safety
/// This relies on undocumented implementation details of ALTREP, so something
/// unexpected might happen.
pub unsafe fn get_altrep_package_name(x: SEXP) -> crate::error::Result<&'static str> {
    if unsafe { ALTREP(x) } != 1 {
        return Err(savvy_err!("Not an ALTREP"));
    }

    let class_name_symbol = unsafe { R_altrep_class_package(x) };
    // Safety: `class_name_symbol` is a `SYMSXP` in R's global symbol table,
    // which is never garbage-collected during an R session, so its `PRINTNAME`
    // `CHARSXP` stays alive for `'static`.
    Ok(unsafe { charsxp_to_str(PRINTNAME(class_name_symbol)) })
}

/// Returns the `data1` of an ALTREP object as `&mut`.
///
/// # Safety
/// Using this on a different type of pointer causes undefined behavior. It's
/// user's responsibility to ensure the underlying pointer is `T`.
pub unsafe fn get_altrep_body_mut_unchecked<T>(x: &mut SEXP) -> crate::error::Result<&mut T> {
    if unsafe { ALTREP(*x) } != 1 {
        return Err(savvy_err!("Not an ALTREP"));
    }

    let ptr = unsafe { crate::get_external_pointer_addr(R_altrep_data1(*x))? as *mut T };
    let ref_mut = unsafe { ptr.as_mut() };
    ref_mut.ok_or(crate::Error::InvalidPointer)
}

/// Returns the `data1` of an ALTREP object as `&`.
///
/// # Safety
/// Using this on a different type of pointer causes undefined behavior. It's
/// user's responsibility to ensure the underlying pointer is `T`.
pub unsafe fn get_altrep_body_ref_unchecked<T>(x: &SEXP) -> crate::error::Result<&T> {
    if unsafe { ALTREP(*x) } != 1 {
        return Err(savvy_err!("Not an ALTREP"));
    }

    let ptr = unsafe { crate::get_external_pointer_addr(R_altrep_data1(*x))? as *const T };
    let ref_mut = unsafe { ptr.as_ref() };
    ref_mut.ok_or(crate::Error::InvalidPointer)
}

// Some helpers

static ALTREP_PANIC_HOOK_INSTALLED: AtomicBool = AtomicBool::new(false);

thread_local! {
    static IN_ALTREP_CALLBACK: Cell<bool> = const { Cell::new(false) };
}

struct HookInstalledGuard;
impl Drop for HookInstalledGuard {
    fn drop(&mut self) {
        ALTREP_PANIC_HOOK_INSTALLED.store(false, Ordering::Release);
    }
}

struct InAltrepGuard(bool);
impl Drop for InAltrepGuard {
    fn drop(&mut self) {
        IN_ALTREP_CALLBACK.with(|flag| flag.set(self.0));
    }
}

// Route panics inside ALTREP callbacks through `savvy::panic_hook::panic_hook`
// (`REprintf`) instead of Rust's default OS stderr hook, without swapping the
// global hook on every `elt()` call.
#[cold]
fn install_altrep_panic_hook() {
    if ALTREP_PANIC_HOOK_INSTALLED.swap(true, Ordering::AcqRel) {
        return;
    }
    let prev = std::panic::take_hook();
    let guard = HookInstalledGuard;
    std::panic::set_hook(Box::new(move |info| {
        let _keep_alive = &guard;
        if IN_ALTREP_CALLBACK.with(|flag| flag.get()) {
            crate::panic_hook::panic_hook(info);
        } else {
            prev(info);
        }
    }));
}

#[inline]
fn catch_altrep_unwind<F, R>(f: F) -> crate::Result<R>
where
    F: FnOnce() -> crate::Result<R>,
{
    if !ALTREP_PANIC_HOOK_INSTALLED.load(Ordering::Acquire) {
        install_altrep_panic_hook();
    }
    let prev = IN_ALTREP_CALLBACK.with(|flag| flag.replace(true));
    let _in_altrep_guard = InAltrepGuard(prev);

    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        Ok(res) => res,
        Err(payload) => {
            let msg = if let Some(s) = payload.downcast_ref::<&str>() {
                (*s).to_string()
            } else if let Some(s) = payload.downcast_ref::<String>() {
                s.clone()
            } else {
                "panic happened".to_string()
            };
            Err(crate::Error::GeneralError(msg))
        }
    }
}

/// Runs a closure inside `catch_unwind` and returns a `SEXP` (untagged on `Ok`,
/// tagged error via `handle_error` on `Err` or panic) for the C trampoline.
#[inline]
pub(crate) fn altrep_sexp_result<F>(f: F) -> SEXP
where
    F: FnOnce() -> crate::Result<SEXP>,
{
    match catch_altrep_unwind(f) {
        Ok(sexp) => sexp,
        Err(e) => crate::handle_error(e),
    }
}

/// Runs a closure inside `catch_unwind`, writes the `Ok` value to `out`, and
/// returns `R_NilValue` on `Ok` or a tagged error `SEXP` on `Err` or panic.
#[inline]
pub(crate) fn altrep_out_result<T, F>(out: *mut T, f: F) -> SEXP
where
    F: FnOnce() -> crate::Result<T>,
{
    match catch_altrep_unwind(f) {
        Ok(val) => {
            unsafe { *out = val };
            unsafe { R_NilValue }
        }
        Err(e) => crate::handle_error(e),
    }
}

#[inline]
pub(crate) fn scalar_integer(v: i32) -> crate::Result<SEXP> {
    unsafe { crate::unwind_protect(|| savvy_ffi::Rf_ScalarInteger(v)) }
}

#[inline]
pub(crate) fn scalar_real(v: f64) -> crate::Result<SEXP> {
    unsafe { crate::unwind_protect(|| savvy_ffi::Rf_ScalarReal(v)) }
}

/// Extracts &T
#[inline]
pub(crate) fn extract_ref_from_altrep<T>(x: &SEXP) -> crate::Result<&T> {
    let ptr = unsafe { crate::get_external_pointer_addr(R_altrep_data1(*x))? as *const T };
    let self_ = unsafe { ptr.as_ref() };
    self_.ok_or(crate::Error::InvalidPointer)
}

/// Extracts &mut T
#[allow(clippy::mut_from_ref)]
#[inline]
pub(crate) fn extract_mut_from_altrep<T>(x: &mut SEXP) -> crate::Result<&mut T> {
    let ptr = unsafe { crate::get_external_pointer_addr(R_altrep_data1(*x))? as *mut T };
    let self_ = unsafe { ptr.as_mut() };
    self_.ok_or(crate::Error::InvalidPointer)
}

/// Extract T
#[inline]
pub(crate) fn extract_from_altrep<T>(x: SEXP) -> crate::Result<T> {
    let val = unsafe { crate::take_external_pointer_value::<T>(R_altrep_data1(x)) }?;
    // Clear any cached materialized data so the consumed ALTREP behaves
    // consistently regardless of whether it was materialized before.
    unsafe { R_set_altrep_data2(x, R_NilValue) };
    Ok(val)
}

/// Checks if the input is the ALTREP of the supposed ALTREP class assigned to
/// the class name.
#[inline]
pub(crate) fn assert_altrep_class(x: SEXP, class_name: &'static str) -> crate::error::Result<()> {
    let class = {
        let catalogue_mutex = ALTREP_CLASS_CATALOGUE.get().ok_or(crate::Error::new(
            "ALTREP_CLASS_CATALOGUE is not initialized",
        ))?;
        let catalogue = catalogue_mutex.lock()?;
        catalogue
            .get(class_name)
            .ok_or(savvy_err!("Failed to get the ALTREP class"))?
            .class_t
    };

    if unsafe { R_altrep_inherits(x, class) == Rboolean_TRUE } {
        Ok(())
    } else {
        Err(savvy_err!(
            "Not an object of the specified ALTREP class ({})",
            class_name
        ))
    }
}
