#[cfg(panic = "unwind")]
use std::cell::Cell;
#[cfg(panic = "unwind")]
use std::sync::Once;

type PanicHookInfo<'a> = std::panic::PanicHookInfo<'a>;

#[cfg(panic = "unwind")]
static INIT_PANIC_HOOK: Once = Once::new();

#[cfg(panic = "unwind")]
thread_local! {
    // Tracks the nesting depth of `#[savvy]` calls on the current thread.
    // Because only R's main thread enters `#[savvy]` functions, this is > 0
    // only on the main thread while inside a `#[savvy]` call, and 0 on any
    // background/worker thread (e.g. rayon) or outside `#[savvy]` calls.
    static IN_SAVVY_CALL: Cell<usize> = const { Cell::new(0) };
}

#[cfg(panic = "unwind")]
struct SavvyCallGuard;

#[cfg(panic = "unwind")]
impl SavvyCallGuard {
    fn enter() -> Self {
        IN_SAVVY_CALL.with(|depth| depth.set(depth.get() + 1));
        Self
    }
}

#[cfg(panic = "unwind")]
impl Drop for SavvyCallGuard {
    fn drop(&mut self) {
        IN_SAVVY_CALL.with(|depth| depth.set(depth.get().saturating_sub(1)));
    }
}

#[cfg(panic = "unwind")]
fn init_panic_hook() {
    INIT_PANIC_HOOK.call_once(|| {
        let prev_hook = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |panic_info| {
            // Use `try_with` to avoid double-panicking if a panic occurs during
            // thread-local destruction.
            let in_savvy_call = IN_SAVVY_CALL
                .try_with(|depth| depth.get() > 0)
                .unwrap_or(false);

            if in_savvy_call {
                panic_hook(panic_info);
            } else {
                prev_hook(panic_info);
            }
        }));
    });
}

/// Runs `f` inside `std::panic::catch_unwind` with savvy's panic hook active on
/// the current thread.
///
/// The global panic hook is installed only once (delegating to the previous
/// hook on other threads or outside `#[savvy]` calls), so worker threads never
/// call `REprintf()` and normal calls don't take the global panic hook lock.
///
/// This is intended for macro-generated `#[savvy]` entry points on R's main
/// thread.
#[doc(hidden)]
#[cfg(panic = "unwind")]
pub fn catch_unwind<F, R>(f: F) -> crate::Result<R>
where
    F: FnOnce() -> crate::Result<R> + std::panic::UnwindSafe,
{
    init_panic_hook();
    let _guard = SavvyCallGuard::enter();

    match std::panic::catch_unwind(f) {
        Ok(orig_result) => orig_result,
        Err(_) => Err(crate::savvy_err!("panic happened")),
    }
}

#[doc(hidden)]
#[cfg(not(panic = "unwind"))]
#[inline]
pub fn catch_unwind<F, R>(f: F) -> crate::Result<R>
where
    F: FnOnce() -> crate::Result<R> + std::panic::UnwindSafe,
{
    f()
}

pub fn panic_hook(panic_info: &PanicHookInfo) {
    // Add indent
    let panic_info_indented = format!("{panic_info}")
        .lines()
        .map(|x| format!("{:indent$}{x}", "", indent = 4))
        .collect::<Vec<String>>()
        .join("\n");

    // Backtrace is available only when the debug info is available.
    #[cfg(debug_assertions)]
    let bt = get_backtrace();
    #[cfg(not(debug_assertions))]
    let bt = "    (Backtrace is not available on the release build)";

    crate::io::r_eprint(
        &format!(
            "panic occured!

Original message:
{panic_info_indented}

Backtrace:
{bt}
"
        ),
        true,
    );
}

// Since savvy generates many wrappers, the backtrace is boringly deep. Try
// cutting the uninteresting part.
#[cfg(debug_assertions)]
fn get_backtrace() -> String {
    let show_full = if let Ok(v) = std::env::var("RUST_BACKTRACE") {
        &v == "1"
    } else {
        false
    };

    // Forcibly captures a full backtrace regardless of RUST_BACKTRACE
    let bt = std::backtrace::Backtrace::force_capture().to_string();

    // try to shorten if the user doesn't require the full backtrace
    if !show_full {
        let bt_short = bt
            .lines()
            .skip_while(|line| !line.contains("std::panic::catch_unwind"))
            // C stacks are not visible from Rust's side and shown as `<unknown>`.
            .take_while(|line| !line.contains("<unknown>"))
            // Add indent
            .map(|x| format!("{:indent$}{x}", "", indent = 4))
            .collect::<Vec<String>>()
            .join("\n");

        if !bt_short.is_empty() {
            return format!(
                "    ...
{bt_short}
    ...

note: Run with `RUST_BACKTRACE=1` for a full backtrace.
"
            );
        }
    }

    // if the user require the full backtrace or the shortened backtrace became mistakenly empty string, show the full backtrace.
    bt.lines()
        .map(|x| format!("{:indent$}{x}", "", indent = 4))
        .collect::<Vec<String>>()
        .join("\n")
}
