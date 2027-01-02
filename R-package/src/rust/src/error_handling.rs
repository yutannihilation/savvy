use savvy::{savvy, savvy_err, savvy_init, NullSexp, Sexp};
use savvy_ffi::DllInfo;
use std::ffi::CString;

use std::sync::{Mutex, OnceLock};

static FOO_VALUE: OnceLock<Mutex<i32>> = OnceLock::new();

#[savvy_init]
fn init_foo_value(dll: *mut DllInfo) -> savvy::Result<()> {
    FOO_VALUE
        .set(Mutex::new(-1))
        .map_err(|_| savvy_err!("Failed to set values"))?;
    Ok(())
}

struct Foo {}

impl Foo {
    fn new() -> Self {
        let v = FOO_VALUE.get().unwrap();
        *v.lock().unwrap() = 1;
        Foo {}
    }
}

impl Drop for Foo {
    fn drop(&mut self) {
        let v = FOO_VALUE.get().unwrap();
        *v.lock().unwrap() = 0;

        // If Foo is dropped, this message should be emmited.
        savvy::r_println!("Foo is Dropped!");
    }
}

#[savvy]
fn get_foo_value() -> savvy::Result<Sexp> {
    match FOO_VALUE.get() {
        Some(x) => {
            let v = *x.lock()?;
            v.try_into()
        }
        None => NullSexp.into(),
    }
}

#[savvy]
fn safe_stop() -> savvy::Result<()> {
    let _foo = Foo::new();

    unsafe {
        savvy::unwind_protect::unwind_protect(|| {
            let msg = CString::new("This is an error from inside unwind_protect()!").unwrap();
            savvy_ffi::Rf_errorcall(savvy_ffi::R_NilValue, msg.as_ptr());
        })?;
    }

    Ok(())
}

#[savvy]
fn raise_error() -> savvy::Result<savvy::Sexp> {
    Err(savvy_err!("This is my custom error"))
}

#[allow(clippy::out_of_bounds_indexing, unconditional_panic)]
#[savvy]
fn must_panic() -> savvy::Result<()> {
    let x = &[1];
    let _ = x[1];
    Ok(())
}

#[savvy]
fn panic_on_worker_thread() -> savvy::Result<()> {
    let handle = std::thread::spawn(|| {
        panic!("worker thread panic");
    });

    match handle.join() {
        Ok(()) => Ok(()),
        Err(_) => Err(savvy_err!("worker thread panicked")),
    }
}

#[savvy]
fn panic_after_reentrant_call(fun: savvy::FunctionSexp) -> savvy::Result<()> {
    let _ = fun.call(savvy::FunctionArgs::new())?;
    panic!("outer panic after reentrant call");
}

#[savvy]
fn safe_warn() -> savvy::Result<()> {
    let _foo = Foo::new();

    savvy::io::r_warn("foo")?;

    Ok(())
}

#[savvy]
fn error_conversion() -> savvy::Result<()> {
    let _ = std::fs::read_to_string("no_such_file")?;
    Ok(())
}

#[savvy]
fn safe_set_dim_mismatch() -> savvy::Result<()> {
    let _foo = Foo::new();

    let mut x = savvy::OwnedIntegerSexp::new(5)?;
    x.set_dim(&[2, 3])?;

    Ok(())
}

#[savvy]
fn safe_set_dim_overflow() -> savvy::Result<()> {
    let _foo = Foo::new();

    let mut x = savvy::OwnedIntegerSexp::new(0)?;
    x.set_dim(&[3_000_000_000_u64, 5])?;

    Ok(())
}
