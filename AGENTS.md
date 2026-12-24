# AGENTS.md

This file provides guidance to AI coding agents when working with code in this repository.

## What this is

savvy is a framework for writing R extensions in Rust (similar to extendr). Users annotate Rust items with `#[savvy]`, and `savvy-cli` generates the C and R wrapper files of their R package.

## Commands

`cargo test` does **not** work for the `savvy` crate itself (the root package), because everything in it needs a live R session. The crates that only parse and generate code are tested with plain `cargo test`.

```sh
# Crates testable without R
cargo test --manifest-path=./savvy-bindgen/Cargo.toml
cargo test --manifest-path=./savvy-macro/Cargo.toml     # insta snapshots + trybuild
cargo test --manifest-path=./savvy-cli/Cargo.toml

# A single test: append a name filter
cargo test --manifest-path=./savvy-bindgen/Cargo.toml test_detect_return_type_self

# Review/accept changed insta snapshots of savvy-macro (needs cargo-insta)
cargo insta review

# The savvy crate itself: needs `R` on PATH and the pkgbuild R package.
# `cargo r-test` is an alias (.cargo/config.toml) for running the in-repo savvy-cli's `test` subcommand.
cargo r-test --features complex        # test savvy (doctests + savvy-test modules)
cargo r-test ./R-package/src/rust/     # test `savvy-cli test` against the example crate

# Regenerate the wrappers of the example R package. CI fails if this leaves a diff.
cargo run --manifest-path ./savvy-cli/Cargo.toml -- update ./R-package

# Print bindgen output for R's headers, as a reference for editing savvy-ffi by hand
cargo xtask show
```

`cargo r-test` runs every extracted test; there is no name filter. `cargo build` at the root works without R, it only warns that `R_INCLUDE_DIR` is missing and skips compiling the C shims.

The R-side integration tests live in `R-package/tests/testthat/` and are run with `devtools::check()` / `devtools::test()` in `R-package/` (CI runs `R CMD check` there). Set `SAVVY_PROFILE=dev` to build the Rust code with the dev profile, as CI does.

The user guide is in `book/` and is built with `cd book && uvx zensical build`.

## Architecture

### Crates

- `savvy-ffi`: hand-written, minimal bindings to R's C API. It is not generated at build time; `xtask show` runs bindgen on `wrapper.h` only to produce a reference to copy from. Only functions that R considers API may be used here: the `check-non-api` workflow greps `savvy-ffi/src/` against R's non-API list. `src/backports/backports.c` supplies newer API functions on older R versions.
- `savvy-bindgen`: the shared core. `ir/` parses `syn` items into `SavvyFn` / `SavvyImpl` / `SavvyStruct` / `SavvyEnum`; `codegen/` emits Rust (`rust.rs`), C (`c.rs`), and R (`r.rs`) from that IR; `parse_file.rs` walks source files and extracts tests. `codegen/templates/` holds the static files `savvy-cli init` writes into a package.
- `savvy-macro`: the `#[savvy]` and `#[savvy_init]` proc macros, a thin layer over `savvy-bindgen`'s Rust codegen.
- `savvy-cli`: the `init`, `update`, `test`, and `extract-tests` subcommands. It parses a crate's sources as text with `syn` (following `mod` declarations from `lib.rs`), so it sees the same items as the macro without compiling anything. It is the only crate distributed as binaries (cargo-dist) and has a higher MSRV than the rest.
- `savvy` (root): the runtime library that user code calls.

Because the macro and the CLI share `savvy-bindgen`, a change to naming or signatures in the IR/codegen changes both the Rust symbols the macro emits and the C/R wrappers the CLI writes. After such a change, regenerate `R-package/` with `savvy-cli update` and update the `savvy-macro` snapshots.

### Call path of a `#[savvy]` function

For `fn foo`, three layers sit between R and the user's Rust:

1. R wrapper in `R/000-wrappers.R` calls `.Call(savvy_foo__impl, ...)`.
2. C function `savvy_foo__impl` in `src/init.c` calls `savvy_foo__ffi` (declared in `src/rust/api.h`) and passes the result to `handle_result()`.
3. The macro generates `savvy_foo__ffi` (`extern "C"`) and `savvy_foo_inner`, which converts arguments, wraps the call in `catch_unwind`, and calls the original `foo`.

Errors cross the Rust/C boundary as a tagged pointer: `savvy::handle_error()` sets the lowest bit of the returned `SEXP`. The C `handle_result()` checks the bit; a `CHARSXP` payload is an error message raised with `Rf_errorcall()`, anything else is an unwind token passed to `R_ContinueUnwind()`. Raising the R error from C, after Rust has returned, is what lets Rust destructors run.

Calls into R's API that can `longjmp` must go through `savvy::unwind_protect()`, which calls the C shim `src/unwind_protect_wrapper.c` (`R_UnwindProtect`) and turns a jump into `Error::Aborted(token)`. The token is an `UnwindToken`, which keeps itself alive via the preserved list until it is dropped, so `unwind_protect()` always leaves the protection stack balanced. `handle_error()` moves it to the protection stack before handing it to C, because `R_ContinueUnwind()` can run cleanup code before the jump, which then restores the stack. The shim is compiled by `build.rs` against `R_INCLUDE_DIR`.

### SEXP wrappers and protection

`src/sexp/` has one module per R type. Each type comes as a pair: a read-only `FooSexp(pub SEXP)` for values received from R, and an `OwnedFooSexp` for values allocated in Rust. Common methods are added by the `impl_common_sexp_ops!` / `impl_common_sexp_ops_owned!` macros in `src/sexp/mod.rs`.

Owned types hold a `token` into a global doubly-linked pairlist (`src/protect.rs`, modelled on cpp11) and release it on `Drop`; this is what keeps them alive across GC. `local_protect()` is the scoped `Rf_protect` guard for temporaries. Values coming from R are not protected because R already protects arguments.

### Tests that need R

`savvy-cli test` extracts doctests and modules marked `#[cfg(feature = "savvy-test")]` (not `#[cfg(test)]`), rewrites each test into a `#[savvy]` function, generates a temporary R package in the OS cache dir that depends on the crate under test, compiles it with `pkgbuild`, and calls every `test_*` function from R. Consequences for tests in `src/`:

- Test functions must return `savvy::Result<()>`; doctest bodies are wrapped in such a function, so `?` works in them.
- Doctest fences other than a bare ```` ``` ```` (`no_run`, `ignore`, `text`, anything else) are skipped.
- Module-level `//!` doctests are found by scanning lines, so docs pulled in with `include_str!` are not seen.
- `super::` and `crate::` in test modules are rewritten by string replacement to the real crate path, so items under test must be `pub`.

### `R-package/`

A real R package (`savvyExamples`) that is both the example and the integration test suite. Its Rust crate at `R-package/src/rust/` depends on savvy by relative path. `R/000-wrappers.R`, `src/init.c`, and `src/rust/api.h` are generated by `savvy-cli update` and must not be edited by hand. `configure`, `cleanup`, `Makevars*.in`, and friends are copies of `savvy-bindgen/src/codegen/templates/`; when changing a template, apply the same change to the copy in `R-package/` (`update` does not rewrite them). `bootstrap.R` copies the workspace crates into the package so that it can be built standalone (used by the wasm CI job).

## Conventions

- `README.md` is generated from `README.qmd`; edit the `.qmd`.
- `CHANGELOG.md` is maintained by hand (release-plz's changelog update is disabled). Add user-facing changes under `[Unreleased]`.
- Commit and PR titles follow Conventional Commits (`feat:`, `fix:`, `chore:`, `feat!:` for breaking changes).
- All crates share one version via `[workspace.package]`; inter-crate dependency versions in each `Cargo.toml` must be bumped together with it.
- `savvy`, `savvy-ffi`, `savvy-macro`, and `savvy-bindgen` must build on the MSRV in the root `Cargo.toml` (checked by the `msrv` workflow), which is why the edition is 2021. `savvy-cli` declares its own, newer `rust-version`.
- The `altrep` feature needs a newer R than the rest of savvy; CI strips it from `R-package/` on the oldest supported R.
- `.github/workflows/release.yml` is generated by cargo-dist from `dist-workspace.toml`; change the config and regenerate rather than editing the workflow.
