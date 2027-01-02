# Changelog

<!-- next-header -->
## [Unreleased] (ReleaseDate)

### Breaking changes

- The `&str` obtained from a SEXP no longer has the `'static` lifetime, but borrows the SEXP wrapper. R can garbage-collect the string once nothing on R's side refers to it, so storing the `&'static str` led to use-after-free in safe Rust (#494). This affects:

  - `iter()` and `to_vec()` of `StringSexp` and `OwnedStringSexp`
  - `names_iter()` and `iter()` of `ListSexp` and `OwnedListSexp`
  - `get_names()` and `get_class()` of all types
  - `&str` arguments of `#[savvy]` functions, which can no longer be `&'static str`

  If you see a compile error like "`x` does not live long enough", convert the value to `String` via `.to_string()`.

- `&str` now implements `TryFrom<&Sexp>` instead of `TryFrom<Sexp>`. Please replace `<&str>::try_from(x)` with `<&str>::try_from(&x)` (#494).

### Bug fixes

- Wrap R API calls that can raise an error with `unwind_protect()` so Rust destructors run on error, including `set_dim()`, `OwnedListSexp::new()`, `FunctionArgs::add()`, `FunctionSexp::call()`, and ALTREP creation. `set_dim()` also now returns an error if a dimension value does not fit in `i32` instead of silently turning it into `0` (#495).
- `r_warn()` now returns an error if the message contains a NUL character, instead of showing an empty warning (#502).
- `eval_parse_text()` now returns an error if the input contains a NUL character, instead of panicking (#502).
- Passing the same object to multiple arguments (including `self`) is now an error if at least one of them is `&mut T` or `T` (e.g., `x$merge(x)` for `fn merge(&mut self, other: &Foo)`). Previously, this was undefined behavior and could read freed memory. Passing the same object is still allowed when all arguments are `&T` (#498).
- `r_println!()` and `r_eprintln!()` without arguments now print a line break instead of nothing, and `savvy_err!()` without arguments is now a compile error (#501).
- `savvy-cli update` now errors with a fix suggestion when it encounters qualified attributes such as `#[savvy::savvy]` or `#[savvy::savvy_init]` (#487).
- `savvy-cli` now supports the `foo.rs` + `foo/bar.rs` module layout, inline `mod` blocks with external child modules, and `#[path = "..."]` attributes (#485).
- The panic hook is now installed once instead of replacing and restoring the global panic hook on every `#[savvy]` call. Panics on background threads (e.g. `rayon` workers) now delegate to the previous panic hook instead of calling R's `REprintf()` off the main thread (#497).
- `Owned*Sexp::try_from_iter()` now returns an empty vector instead of a length-1 vector of uninitialized memory or crashing when an iterator with an upper `size_hint()` yields no elements (#481).
- Doc examples containing Rust attributes (e.g., `#[derive(Debug)]`) no longer break `savvy-cli update`, `savvy-cli test`, or `savvy-cli extract-tests`; doctest `#` line hiding now follows rustdoc's rules (`#`, `# `, and `##` escaping) (#486).
- `#[savvy]` functions now compile when an argument has the same name as the function itself, `self__`, or internal identifiers used in generated Rust wrappers such as `savvy_<fn>_inner` (#80).
- ALTREP methods now cleanly raise an R error when the underlying external pointer is null (e.g., after `try_from_altrep()` consumes it) or when a Rust panic occurs inside an ALTREP trait method, instead of aborting, segfaulting, or returning bogus fallback values (#221).

### Minor improvements

- Fix misleading error messages and CLI help texts (#493).
- Show the full backtrace when `RUST_BACKTRACE=full` (in addition to `RUST_BACKTRACE=1`) and fix a typo in the panic message (#503).

## [v0.11.1] (2026-12-29)

This release focuses on fixing a CRAN check NOTE on R-devel and Windows build/runtime failures with Rust >= 1.100 and >= 1.101. Because `savvy-cli update` only regenerates the C/R wrapper files and does not modify build templates, existing packages need both an automatic binding update and manual updates to their Windows build files:

1. **Manually update Windows build files (`-lsynchronization` and Rust's LLD linker)**: `savvy-cli update` does **not** update these files automatically. Please compare your package against the latest templates and apply the changes manually:
   - [`src/Makevars.win.in`][`Makevars.win.in`]: add `-lsynchronization` to `PKG_LIBS` (for Rust >= 1.100), and replace the hardcoded linker settings with `@LINK_FLAGS@` and `@CARGO_LINKER@` (for Rust >= 1.101). Note that `{}` in the template is a placeholder for your crate name.
   - [`configure.win`]: update to check whether Rust's bundled LLD is needed and substitute `@LINK_FLAGS@` and `@CARGO_LINKER@`.
   - [`tools/needs-rust-linker.R`]: add this new helper script to your package's `tools/` directory.

2. **Regenerate bindings (`R_forceSymbols`)**: Update `savvy-cli` and re-run update so `src/init.c` calls `R_forceSymbols(dll, TRUE)`:

   ```r
   savvy::download_savvy_cli()
   savvy::savvy_update()
   ```

   (If you use the CLI directly, install the latest `savvy-cli` and run `savvy-cli update`.)

### Bug fixes

- The generated `R_init_*()` function now calls `R_forceSymbols(dll, TRUE)`. Without this, `R CMD check --as-cran` on R-devel is expected to report a NOTE about native routine registration (#474).
- `savvy-cli init` now adds `-lsynchronization` to `PKG_LIBS` in `src/Makevars.win.in`. Without this, linking fails on Windows with Rust >= 1.100 (`undefined reference to 'WaitOnAddress'`) (#479).
- `savvy-cli init` now generates configuration files that link the package with the LLD bundled with Rust when Rust is >= 1.101 and GNU ld is older than 2.44 (e.g. Rtools45). Without this, the package builds on x86_64 Windows, but crashes R with an access violation when the Rust code is called. Thanks @Yousa-Mirage! (#510)

### Minor improvements

- `savvy-cli test` now calls the routines via the registered symbol objects, in the same way as an installed package does, because `R_forceSymbols(dll, TRUE)` disables looking up a routine by its name (#475).

[`configure.win`]: https://github.com/yutannihilation/savvy/blob/main/savvy-bindgen/src/codegen/templates/configure.win
[`Makevars.win.in`]: https://github.com/yutannihilation/savvy/blob/main/savvy-bindgen/src/codegen/templates/Makevars.win.in
[`tools/needs-rust-linker.R`]: https://github.com/yutannihilation/savvy/blob/main/savvy-bindgen/src/codegen/templates/needs-rust-linker.R

## [v0.11.0] (2026-09-06)

### Major changes

- Savvy supports older R (>= 4.2) and Rust (>= 1.81), reverting the Rust edition to 2021 (#461).
  - Note that, while most of the features work with R >= 4.2, the `altrep` feature requires R >= 4.3.

### Minor improvements

- Update the syn crate to v3 (#455).
- `savvy-cli init` now generates configuration files compatible with [ARM64 Windows] (`aarch64-pc-windows-gnullvm` target). Note that this change is not automatically reflected by `savvy-cli update`, so please update these files manually: [`configure.win`] (#459).

[ARM64 Windows]: https://contributor.r-project.org/windows-arm64/#rust-support

### Bug fixes

- `OwnedListSexp::set_name_and_value()` now protects the input value from getting GC-ed (#462).

## [v0.10.2] (2026-04-23)

### Minor improvements

- Pass `-ffat-lto-objects` when compiling `unwind_protect_wrapper.c` (and `altrep_class.c` in `savvy-ffi`) on non-macOS platforms. Without this, R build environments that inject `-flto=N` via `CFLAGS` (e.g. the gcc-SAN builder) produce slim LTO objects whose symbols are missing from the archive index after Rust bundles them into the final staticlib, causing `undefined symbol` errors at package load.

## [v0.10.1] (2026-04-13)

### Minor improvements

- The `configure` and `Makevars.in` templates generated by `savvy-cli` now set `MACOSX_DEPLOYMENT_TARGET` (defaulting to `11.0`) before invoking `cargo` on macOS. This silences a linker warning on `R CMD check` caused by the Rust `cc` crate falling back to the SDK version when compiling `unwind_protect_wrapper.c`, which can be newer than R's deployment target. e.g.
  ```
  ld: warning: object file (...unwind_protect_wrapper.o) was built for newer 'macOS' version (26.2) than being linked (15.0)
  ```

  Since `unwind_protect_wrapper.c` is simple and uses no version-specific APIs, this is purely a warning — there's no actual incompatibility, so ordinary users can safely ignore it. **It only matters when submitting to CRAN.** Existing packages do not pick this up automatically (the templates are generated only at package creation), so CRAN-bound packages should either regenerate the files with the latest `savvy-cli` or compare against the new templates and apply the diff manually.

  Note: if your package (or its dependencies) builds more complex C/C++ code via the `cc` crate that requires newer macOS APIs, the `11.0` default may be too low. See [string2path#202](https://github.com/yutannihilation/string2path/pull/202) for an example of detecting the deployment target from R's compiler.

## [v0.10.0] (2026-04-10)

### Breaking changes

- Use Rust 2024 edition. Now the MSRV is 1.88 (#438).

## [v0.9.4] (2026-04-08)

### Minor improvements

- Fix "not terminated with a newline" NOTE (#434).
- Do not add double new lines to "api.h" (#434).

## [v0.9.3] (2026-03-31)

### Minor improvements

- Remove non-API (R >= 4.6) `R_UnboundValue` (#430).

## [v0.9.2] (2026-01-05)


## [v0.9.1] (2026-01-05)

### New features

- Added `ObjSexp` to represent an S7 or S4 object. You can now use it as an
  argument of a function to accept an S7/S4. Thanks @eitsupi! (#422)

### Minor improvements

- Replaced the "non-API" calls, `ATTRIB` and `ALTREP_CLASS`, with
  `R_altrep_class_name` and `R_altrep_class_package` on R > 4.6. (#420, #423)

## [v0.9.0] (2025-11-24)

### New features

- The R object generated from a Rust struct now has one additional S3 class
  `PKG_NAME::STRUCT_NAME` in addition to the bare struct name. This is useful
  if you want to avoid name collisions between packages. Thanks @eitsupi! (#404)

### Minor improvements

- Bump MSRV to 1.81 and remove the dependency of rustversion crate (#412).

## [v0.8.14] (2025-10-25)

### New features

- `savvy-cli` got a new optional argument to specify the path to the Rust code dir (#402).

## [v0.8.13] (2025-07-28)

### New features

- `Sexp` now has `.is_scalar_na()`, which returns `true` if the SEXP is a length-1 of
  vector containing `NA`. This is useful when you want to let your function accept
  `NA` in addition to a typed vector (#391).

  ```rs
  #[savvy]
  fn some_func_handling_double(x: savvy::Sexp) -> savvy::Result<savvy::Sexp> {
      if x.is_scalar_na() {
          // treat NA
      }

      let x_real: RealSexp = x.try_into()?;

      ...
  }
  ```

## [v0.8.12] (2025-07-20)

### New features

- `AltInteger` and `AltReal` trait now provide `sum()`, `min()` and `max()` (#380).

### Minor improvements

- Unsupported return types like `savvy::Result<String>` now fail with a better
  compile error message (#382).
- The iterators returned by `.iter()` etc. are now properly annotated with
  lifetimes. This should not break any existing code, but please report if
  you find any issues.

### Bug fixes

- `Sexp::is_numeric()` now returns `false` for a logical vector, e.g. `NA` (#387).

## [v0.8.11] (2025-06-25)

- Now the template `configure` script accepts the following customization (#374)
  - `SAVVY_PROFILE` envvar to override profile (e.g. `SAVVY_PROFILE=bench` means `--profile bench`)
  - `SAVVY_FEATURES` envvar to add features (e.g. `SAVVY_FEATURES=a b` means `--features 'a b'`)

## [v0.8.10] (2025-04-18)

- Fix memory leak related to `R_UnwindProtect()` (#368).

## [v0.8.9] (2025-04-12)

- Fix handling of 0-length vectors ([#365](https://github.com/yutannihilation/savvy/issues/365)). Thanks @etiennebacher and @eitsupi for investigating the issue!

## [v0.8.8] (2025-03-26)

- Improve `Makevars.in` and `Makevars.win.in` to clean up intermediate objects in order to avoid a CRAN check warning ([#355](https://github.com/yutannihilation/savvy/issues/355)).

## [v0.8.7] (2025-03-16)

- Tweak some line breaks ([#353](https://github.com/yutannihilation/savvy/pull/353), [#350](https://github.com/yutannihilation/savvy/pull/350)).

## [v0.8.6] (2025-02-08)

### Bug fixes

- Remove mistakenly commited CRLF.

## [v0.8.5] (2025-02-08)

### Minor improvements

- Drop dependency on the once_cell crate by using `std::sync::OnceLock` instead.
  Consequently, the MSRV is bumped to 1.70.

## [v0.8.4] (2025-02-08)

(No changes to note. This is mistakenly published without the change intended to be included...)

## [v0.8.3] (2025-01-11)

### New features

- savvy CLI can handle function definitions with `#[cfg()]` switch (See [#333](https://github.com/yutannihilation/savvy/issues/333)
  for more details).

## [v0.8.2] (2024-12-25)

### New features

- savvy CLI is now available for Arm Windows thanks to [cargo-dist's cross-compilation feature](https://opensource.axo.dev/cargo-dist/book/ci/customizing.html#cross-compilation).

## [v0.8.1] (2024-11-17)

### Bug fixes

- Now a package generated by `savvy init` doesn't ignore `.cargo`.

## [v0.8.0] (2024-10-31)

### New features

Like [anyhow], now you can use `?` to propagate any error that implements the
`std::error::Error` trait.

[anyhow]: https://docs.rs/anyhow/latest/anyhow/index.html

```rust
#[savvy]
fn no_such_file() -> savvy::Result<()> {
    // previously, you had to write .map_err(|e| e.to_string().into())
    let _ = std::fs::read_to_string("no_such_file")?;
    Ok(())
}
```

If you want to implement your own error type and the conversion to
`savvy::Error`, please specify `use-custom-error` feature to opt-out the
auto-conversion to avoid conflict with `impl From<dyn std::error::Error> for savvy::Error`

```toml
savvy = { version = "...", features = ["use-custom-error"] }
```

### Breaking changes

By introducing the anyhow-like conversion, savvy loses the error conversion from
a string (e.g. `Err("foo".into())`). Instead, please use `savvy_err!()` macro,
which is a shorthand of `Error::new(format!(...))`.

```rust
#[savvy]
fn raise_error() -> savvy::Result<savvy::Sexp> {
    Err(savvy_err!("This is my custom error"))
}
```

### Minor improvements

- `NumericScalar::as_usize()` and `NumericSexp::iter_usize()` now rejects
  numbers larger than `2^32` on 32-bit targets (i.e. webR). Thanks @eitsupi!

## [v0.7.2] (2024-10-27)

### Minor improvements

- savvy now generates a reduced number of R functions.

- savvy-cli now rejects a package name containing `.`.

## [v0.7.1] (2024-10-21)

### Bug fixes

- `NumericScalar::as_usize()` and `NumericSexp::iter_usize()` now fail if the
  number is larger than `2^53 - 1` because this is the maximum number that can
  be safely converted to usize.

## [v0.7.0] (2024-10-20)

### Breaking changes

Removed `TryFrom<Sexp> for usize`, so the following code no longer compiles.

```rust
#[savvy]
fn foo(x: usize) -> savvy::Result<()> {
    ...
}
```

Instead, you can use `i32` and convert it to `usize` by yourself. If you are
sure the input number is never negative, you can just use the `as` conversion.
If you are not sure, you should use `<usize>::try_from()` and handle the error
by yourself. Also, please be aware you need to handle NA as well.

```rust
#[savvy]
fn foo(x: i32) -> savvy::Result<()> {
    if x.is_na() {
        return Err(savvy_err!("cannot convert NA to usize"));
    }

    let x = <usize>::try_from(x)?;

    ...
}
```

Alternatively, you can use newly-added methods, `NumericScalar::as_usize()` and
`NumericSexp::iter_usize()`. What's good is that this can handle integer-ish
numeric, which means you can allow users to input a larger number than the
integer max (2147483647)!

```rust
fn usize_to_string_scalar(x: NumericScalar) -> savvy::Result<Sexp> {
    let x_usize = x.as_usize()?;
    x_usize.to_string().try_into()
}
```

```r
usize_to_string_scalar(2147483648)
#> [1] "2147483648"
```

## [v0.6.8] (2024-09-17)

### Minor improvements

- `savvy init` now generates
  - slightly better `configure` script that checks if `cargo` command is available
  - `cleanup` script to remove the generated `Makevars` after compilation
  - `configure.win` and `cleanup.win`
  - `src/Makevars.win.in` instead of `src/Makevars.win` for consistency with Unix-alikes

## [v0.6.7] (2024-09-05)

### Minor improvements

- Remove the use of non-API call `Rf_findVarInFrame`.

- Now the GitHub release includes an installation script to install the savvy
  CLI into `$CARGO_HOME/bin`, thanks to [cargo-dist]. This should make it easier
  to use `savvy-cli` on CI.
  ```sh
  curl --proto '=https' --tlsv1.2 -LsSf https://github.com/yutannihilation/savvy/releases/download/v0.6.7/savvy-cli-installer.sh | sh
  ```

[cargo-dist]: https://opensource.axo.dev/cargo-dist/

- Improve handling of raw identifiers (e.g. `r#struct`) more.

## [v0.6.6] (2024-09-04)

### Bug fixes

- Fix inappropriate use of `PROTECT`. Thanks @t-kalinowski!

- Handle raw identifiers (e.g. `r#struct`) correctly.

## [v0.6.5] (2024-07-02)

### New features

- Add support for raw, including ALTRAW.  
  Please be aware that, while this support was added for consistency, I bet it's
  really rare that a raw vector is actually needed; if you want to deal with a
  binary data on Rust's side, your primary option should be to store it in an
  external pointer (of a struct you define) rather than an R's raw vector.

### Minor improvements

- Wrapper environment of a Rust struct or enum now cannot be modified by users.

- Remove the use of the following non-API calls:
  - `Rf_findVarInFrame3`
  - `STRING_PTR`
  - `DATAPTR`

## [v0.6.4] (2024-05-25)

### New features

- New function `r_warn()` safely show a warning. Note that, a warning can raise
  error when `options(warn = 2)`, so you should not ignore the error from
  `r_warn()`. The error should be propagated to the R session.

- Savvy now translates `Option<T>` as an optional argument, i.e., an argument
  with the default value of `NULL`.

  Example:

  ```rust
  #[savvy]
  fn default_value_vec(x: Option<IntegerSexp>) -> savvy::Result<Sexp> {
      if let Some(x) = x {
          x.iter().sum::<i32>().try_into()
      } else {
          (-1).try_into()
      }
  }
  ```

  ```r
  default_value_vec(1:10)
  #> [1] 55

  default_value_vec()
  #> [1] -1
  ```

### Bug fixes

- `r_print!()` and `r_eprint!()` now can print strings containing `%`.

### Breaking changes

- The notation for `savvy-cli test` is now changed to `#[cfg(feature =
"savvy-test")]` from `#[cfg(savvy_test)]`. This is to avoid the upcoming
  change in Cargo ([ref](https://blog.rust-lang.org/2024/05/06/check-cfg.html)).

## [v0.6.3] (2024-05-05)

### New features

- New types `NumericSexp` and `NumericScalar` are added to handle both integer
  and double. You can get a slice via `as_slice_*()` or an iterator via
  `iter_*()`.

  ```rust
  #[savvy]
  fn times_two(x: NumericSexp) -> savvy::Result<Sexp> {
      let mut out = OwnedIntegerSexp::new(x.len())?;

      for (i, v) in x.iter_i32().enumerate() {
          let v = v?; // The item of iter_i32() is Result because the conversion can fail.
          if v.is_na() {
              out[i] = i32::na();
          } else {
              out[i] = v * 2;
          }
      }

      out.into()
  }
  ```

  You can also use `.into_typed()` to handle integer and double differently.

  ```rust
  #[savvy]
  fn times_two(x: NumericSexp) -> savvy::Result<savvy::Sexp> {
      match x.into_typed() {
          NumericTypedSexp::Integer(i) => times_two_int(i),
          NumericTypedSexp::Real(r) => times_two_real(r),
      }
  }
  ```

- Savvy now provides `r_stdout()` and `r_stderr()` to be used with interfaces
  that require `std::io::Write`. Also, you can use `savvy::log::env_logger()` to
  output logs to R's stderr. Here's an example usage:

  ```rust
  use savvy::savvy_init;
  use savvy_ffi::DllInfo;

  #[savvy_init]
  fn init_logger(dll_info: *mut DllInfo) -> savvy::Result<()> {
      savvy::log::env_logger().init();
      Ok(())
  }
  ```

### Breaking changes

- `AltList` now loses `names` argument in `into_altrep()` for consistency.
  Please use `set_names()` on the resulted `Sexp` object.

  ```rust
  let mut out = v.into_altrep()?;
  out.set_names(["one", "two"])?;
  Ok(out)
  ```

## [v0.6.2] (2024-05-04)

### New features

- New macro `#[savvy_init]` makes the function executed when the DLL is loaded
  by R. This is useful for initializaing resources. See [the guide](https://yutannihilation.github.io/savvy/guide/initialization_routine.html) for more details.

  Example:

  ```rust
  use std::sync::OnceLock;

  static GLOBAL_FOO: OnceLock<Foo> = OnceLock::new();

  #[savvy_init]
  fn init_global_foo(dll_info: *mut DllInfo) -> savvy::Result<()> {
      GLOBAL_FOO.get_or_init(|| Foo::new());

      Ok(())
  }
  ```

- Savvy now experimentally supports ALTREP. See [the guide](https://yutannihilation.github.io/savvy/guide/altrep.html) for more details.

  Example:

  ```rust
  struct MyAltInt(Vec<i32>);

  impl MyAltInt {
      fn new(x: Vec<i32>) -> Self {
          Self(x)
      }
  }

  impl savvy::IntoExtPtrSexp for MyAltInt {}

  impl AltInteger for MyAltInt {
      const CLASS_NAME: &'static str = "MyAltInt";
      const PACKAGE_NAME: &'static str = "TestPackage";

      fn length(&mut self) -> usize {
          self.0.len()
      }

      fn elt(&mut self, i: usize) -> i32 {
          self.0[i]
      }
  }
  ```

## [v0.6.1] (2024-04-26)

### Minor improvements

- Now savvy no longer uses `SETLENGTH`, which is a so-called "non-API" thing.

## [v0.6.0] (2024-04-20)

### Breaking changes

- `savvy-cli test` now parses test modules marked with `#[cfg(savvy_test)]`
  instead of `#[cfg(test)]`. The purpose of this change is to let `cargo test`
  run for the tests unrelated to a real R sessions.

- Savvy now generates different names of Rust functions and C functions;
  previously, the original function name is used for the FFI functions, but now
  it's `savvy_{original}_ffi`. This change shouldn't affect ordinary users.

  This change was necessary to let `#[savvy]` preserve the original function so
  that we can write unit tests on the function easily. One modification is that
  the function is made public. For more details, please read the [Testing section](https://yutannihilation.github.io/savvy/guide/test.html)
  in the guide.

- The generated R wrapper file is now named as `000-wrappers.R` instead of
  `wrappers.R`. This makes the file is loaded first so that you can override
  some of the R functions (e.g., a `print()` method for an enum) in another R
  file. The old wrapper file `wrappers.R` is automatically deleted by `savvy-cli
update`

### New features

- Added a function `eval_parse_text()`, which is an equivalent to R's idiom
  `eval(parse(text = ))`. This is mainly for testing purposes.

- Added a function `is_r_identical()`, which is an equivalent to R's
  `identical()`. This is mainly for testing purposes.

- Added a function `assert_eq_r_code()` if the first argument has the same data
  as the result of the R code of the second argument.

  Example:

  ```rust
  let mut x = savvy::OwnedRealSexp::new(3)?;
  x[1] = 1.0;
  x[2] = 2.0;
  assert_eq_r_code(x, "c(0.0, 1.0, 2.0)");
  ```

- `savvy-cli test` now picks `[dev-dependencies]` from the crate's `Cargo.toml`
  as the dependencies to be used for testing.

- `savvy-cli test` got `--features` argument to add features to be used for
  testing.

## [v0.5.3] (2024-04-16)

### New features

- Savvy now catches crash not only on the debug build, but also on the release
  build if `panic = "unwind"`. Instead, now `savvy-cli init` generates a
  `Cargo.toml` with a release profile of `panic = "abort"`. You need to modify
  this setting if you really want to catch panics on the release build.

- `savvy-cli update` now ensures `.Rbuildignore` contains `^src/rust/.cargo$`
  and `^src/rust/target$`.

- `savvy-cli test` now uses OS's cache dir instead of the `.savvy` directory.

### Fixed bugs

- Now `savvy-cli test` works for other crates than savvy.

## [v0.5.2] (2024-04-14)

### New features

- Now savvy's debug build (when `DEBUG` envvar is set to `true`, i.e.,
  `devtools::load_all()`), panic doesn't crash R session and shows bactrace.
  This is useful for investigating what's the cause of the panic.

  Please keep in mind that, in Rust, panic is an **unrecoverable error**. So,
  not crashing doesn't mean you are saved.

- `savvy-cli test` no longer relies on the savvy R package.

### Fixed bugs

- Fixed a bug in `try_from_iter()` when the actual length is different than the
  size reported by `size_hint()`.

- `savvy-cli test` now uses the local crate as the path dependency, instead of
  using the savvy crate fixedly.

## [v0.5.1] (2024-04-13)

### New features

- An experimental new subcommand `savvy-cli test` runs tests by extracting and
  wrapping the test code with a temporary R package. This is because savvy
  always requires a real R session, which means `cargo test` doesn't work. Note
  that this relies on the savvy R package. Please install it before trying this.

  ```r
  install.packages("savvy", repos = c("https://yutannihilation.r-universe.dev", "https://cloud.r-project.org"))
  ```

- `savvy-cli init` now generates `Makevars` that supports debug build when
  `DEBUG` envvar is set to `true` (i.e., in `devtools::load_all()`).

## [v0.5.0] (2024-04-05)

### Breaking changes

- To support enum properly (the details follow), now savvy requires to put
  `#[savvy]` macro also on `struct`.

  ```rust
  #[savvy]   // NEW!
  struct Person {
      pub name: String,
  }

  #[savvy]
  impl Person {
  ```

  This might be a bit inconvenient on the one hand, but, on the other hand,
  several good things are introduced by this change! See the New Features
  section.

### New features

- Now `#[savvy]` macro supports enum to express the possible options for a
  parameter. This is useful when you want to let users specify some option
  without fear of typo. See [the guide](https://yutannihilation.github.io/savvy/guide/enum.html) for more details.

  Example:

  ```rust
  /// @export
  #[savvy]
  enum LineType {
      Solid,
      Dashed,
      Dotted,
  }

  /// @export
  #[savvy]
  fn plot_line(x: IntegerSexp, y: IntegerSexp, line_type: &LineType) -> savvy::Result<()> {
      match line_type {
          LineType::Solid => {
              ...
          },
          LineType::Dashed => {
              ...
          },
          LineType::Dotted => {
              ...
          },
      }
  }
  ```

  ```r
  plot_line(x, y, LineType$Solid)
  ```

- Savvy now allows `impl` definition over multiple files. It had been a headache
  that it wouldn't compile when you specified `#[savvy]` on `impl` of a same
  struct multiple times. But now, you can split the `impl` not only within a
  same file but also over multiple files.

- `OwnedListSexp` and `ListSexp` gains `unchecked_*()` variants of the `set` and
  `get` methods for a fast but unsafe operation. Thanks @daniellga!

## [v0.4.2] (2024-04-01)

### New features

- `OwnedIntegerSexp` and etc now have `try_from_iter()` method for constructing
  a new instance from an iterator.

  Example:

  ```rust
  #[savvy]
  fn filter_integer_odd(x: IntegerSexp) -> savvy::Result<Sexp> {
      // is_na() is to propagate NAs
      let iter = x.iter().copied().filter(|i| i.is_na() || *i % 2 == 0);
      let out = OwnedIntegerSexp::try_from_iter(iter)?;
      out.into()
  }
  ```

- `OwnedIntegerSexp` and etc now have `try_from_slice()` method for constructing
  a new instance from a slice or vec. This conversion is and has been possible
  via `try_from()`, but this method was added for discoverability.

- `OwnedIntegerSexp` and etc now have `try_from_scalar()` method for
  constructing a new instance from a scalar value (e.g. `i32`). This conversion
  is and has been possible via `try_from()`, but this method was added for
  discoverability.

- `savvy-cli update` and `savvy-cli init` now tries to parse the Rust files
  actually declared by `mod` keyword.

## [v0.4.1] (2024-03-30)

### Breaking changes

- `Sexp` loses `is_environment()` method becuase this isn't useful, considering
  savvy doesn't support environment.

### New features

- `get_dim()` and `set_dim()` are now available also on `Sexp`.

- Now savvy allows to consume the value behind an external pointer. i.e., `T`
  instead of `&T` or `&mut T` as the argument. After getting consumed, the
  pointer is null, so any function call on the already-consumed R object results
  in an error. See [the guide](https://yutannihilation.github.io/savvy/guide/struct.html) for more details.

  Example:

  ```rust
  struct Value {};
  struct Wrapper { inner: Value }

  #[savvy]
  impl Value {
    fn new() -> Self {
      Self {}
    }
  }

  #[savvy]
  impl Wrapper {
    fn new(value: Value) -> Self {
      Self { inner: value }
    }
  }
  ```

  ```r
  v <- Value$new()
  w <- Wrapper$new(v)  # value is consumed here.

  w <- Wrapper$new(v)
  #> Error: This external pointer is already consumed or deleted
  ```

- `Sexp` now has `assert_integer()` etc to verify the type of the underlying
  SEXP is as expected.

## [v0.4.0] (2024-03-27)

### Breaking changes

- `#[savvy]` on a struct's `impl` now generates the same name of R object that
  holds all the accociated functions. For example, previously the below code
  generates a constructor `Person()`, but now the constructor is available as
  `Person$new()`.

  ```rust
  struct Person {
      pub name: String,
  }

  /// @export
  #[savvy]
  impl Person {
      fn new() -> Self {
          Self {
              name: "".to_string(),
          }
      }
  }
  ```

### New features

- A struct marked with `#[savvy]` can be used as the return type of the
  associated function. In conjunction with the change in v0.3.0, now a
  user-defined struct can be used more flexibly than before. Please refer to
  [the "Struct" section of the
  guide](https://yutannihilation.github.io/savvy/guide/struct.html)
- An experimental support on complex is added under `compex` feature flag.
  `ComplexSexp` and `OwnedComplexSexp` are the corresponding Rust types.
- `OwnedIntegerSexp` and etc now have `set_na(i)` method for shorthand of
  `set_elt(i, T::na())`. This is particularly useful for `OwnedLogicalSexp`
  because its setter interface `set_elt()` only accepts `bool` and no missing
  values.

### Fixed bugs

- An expert-only method `new_without_init()` now skips initialization as
  intended.

## [v0.3.0] (2024-03-24)

### New features

- Now user-defined struct can be used as an argument of `#[savvy]`-ed functions.
  It must be specified as `&Ty` or `&mut Ty`, not `Ty`.

  Example:

  ```rust
  struct Person {
      pub name: String,
  }

  #[savvy]
  impl Person {
      fn get_name(&self) -> savvy::Result<savvy::Sexp> {
          let name = self.name.as_str();
          name.try_into()
      }
  }

  #[savvy]
  fn get_name_external(x: &Person) -> savvy::Result<savvy::Sexp> {
      x.get_name()
  }
  ```

### Fixed bugs

- Previously, `savvy-cli init` and `savvy-cli update` didn't handle the package
  name properly ("packageName" vs "package_name"). Now it's fixed.

### Breaking changes

- While this is described in the New features section, it was already allowed to
  specify user-defined structs as argument if the user defines the necessary
  `TryFrom` implementations propoerly. At that time, specifying it without `&`
  was possible, but now it's not allowed. Anyway, as this was undocumented and
  expert-only usage, I expect no one notices this breaking change.

## [v0.2.20] (2024-03-23)

## [v0.2.19] (2024-03-23)

### New features

- `LogicalSexp` and `OwnedLogicalSexp` now have `as_slice_raw()` method. This
  is an expert-only function which might be found useful when you really need
  to distinguish NAs.

### Minor improvements

- `savvy-cli init` now generates `<dllname>-win.def` to avoid the infamous
  "export ordinal too large" error on Windows.

## [v0.2.18] (2024-03-11)

### Minor improvements

- The version requirement is a bit more strict now.

## [v0.2.17] (2024-03-10)

### Breaking changes

- `get_dim()` now returns `&[i32]` instead of `Vec<usize>` to avoid allocation.
  If the matrix library requires `usize`, you need to convert the `i32` to
  `usize` by yourself now.
  Accordingly, `set_dim()` now accepts both `&[i32]` and `&[usize]`.

## [v0.2.16] (2024-03-03)

### Breaking changes

- `fake-libR` feature is withdrawn. Instead, Windows users can add this build
  configuration to avoid the linker error:
  ```toml
  [target.x86_64-pc-windows-msvc]
  rustflags = ["-C", "link-arg=/FORCE:UNRESOLVED"]
  ```

## [v0.2.15] (2024-03-02)

### New features

- Previously, if a crate uses savvy, `cargo test` fails to compile on Windows
  even if the test code doesn't use the savvy API at all. This is because the
  symbols from Rinternals.h needs to be resolved. You can add `savvy` with
  `fake-libR` feature in `dev-dependencies` to avoid this issue.

### Fixed bugs

- Reject invalid external pointers so that the R session doesn't crash.

## [v0.2.14] (2024-02-14)

### Fixed bugs

- `savvy-cli update` and `savvy-cli init` now correctly overwrite the existing
  files.

## [v0.2.13] (2024-02-14)

### Fixed bugs

- The savvy-cli crate now requires Rust >= 1.74 because this is clap's MSRV.

## [v0.2.12] (2024-02-14)

### New features

- `savvy-cli init` now adds `SystemRequirements` to the `DESCRIPTION` file.

### Fixed bugs

- `savvy-cli` now works if it's invoked outside of the R package directory.
- `savvy-cli init` now generates the build configuration with a workaround for
  the case of the `gnu` toolchain on Windows.

## [v0.2.11] (2024-02-04)

## [v0.2.10] (2024-02-04)

### Fixed bugs

- Fix the wrong implementation of `to_vec()`.

## [v0.2.9] (2024-01-27)

### Breaking changes

- `Function.call()` now uses `FunctionArgs` to represent function arguments.
  This is necessary change in order to protect function arguments from GC-ed
  unexpectedly. The previous interface requires users to pass `Sexp`, which is
  unprotected.
- `Function.call()` now doesn't require the environment to be executed because
  it rarely matters. Accordingly, `Environment` is removed from the API.

## [v0.2.8] (2024-01-26)

### Breaking changes

- `savvy-cli init` now produces `Makevars.in` and `configure` instead of
  `Makevars` in order to support WebR transparently. One limitation on Windows
  is that `configure` cannot be set executable; you have to run the following
  command by yourself.

  ```sh
  git update-index --add --chmod=+x ./configure
  ```

### New features

- Add an experimental support for function and environment.

## [v0.2.7] (2024-01-25)

### New features

- (Experimentally) support WebR by not using `R_UnwindProtect()`.

## [v0.2.6] (2024-01-20)

### Fixed bugs

- Fix misuses of `Rf_mkCharLenCE()` which caused compilation error on ARM64
  Linux.

## [v0.2.5] (2024-01-20)

### Breaking changes

- `ListSexp` now returns an `Sexp` instead of a `TypedSexp`. Use `.into_typed()`
  to convert an `Sexp` to a `TypedSexp`.

### New features

- Add `is_null()`.
- Add `as_read_only()` to `OwnedListSexp` as well.
- Add `cast_unchecked()` and `cast_mut_unchecked()` for casting an external
  pointer to a concrete type. Note that this is only needed for "external"
  external pointers.

## [v0.2.4] (2024-01-15)

## [v0.2.2] (2024-01-15)

### Breaking changes

- `r_print!` and `r_eprint!` are now macro that wraps `format!`, so you can use
  them just like Rust's `print!` macro. There are also `r_println!` and
  `r_eprintln!` available.

### New features

- Support scalar `usize` input.
- Add methods to access and modify attributes:
  - `get_attrib()` / `set_attrib()`
  - `get_names()` / `set_names()`
  - `get_class()` / `set_class()`
  - `get_dim()` / `set_dim()`
- A struct marked with `#[savvy]` now has `try_from()` for `Sexp`.

### Fixed bugs

- Newly-created R vectors (`Owned*Sexp`) are now properly initialized. If you
  really want to skip the initialization for some great reason, you can use
  `new_without_init()` instead of `new()`.
- `#[savvy]` now accepts `savvy::Sexp` as input.

<!-- next-url -->
[Unreleased]: https://github.com/yutannihilation/savvy/compare/v0.11.1...HEAD
[v0.11.1]: https://github.com/yutannihilation/savvy/compare/v0.11.0...v0.11.1
[v0.11.0]: https://github.com/yutannihilation/savvy/compare/v0.10.2...v0.11.0
[v0.10.2]: https://github.com/yutannihilation/savvy/compare/v0.10.1...v0.10.2
[v0.10.1]: https://github.com/yutannihilation/savvy/compare/v0.10.0...v0.10.1
[v0.10.0]: https://github.com/yutannihilation/savvy/compare/v0.9.4...v0.10.0
[v0.9.4]: https://github.com/yutannihilation/savvy/compare/v0.9.3...v0.9.4
[v0.9.3]: https://github.com/yutannihilation/savvy/compare/v0.9.2...v0.9.3
[v0.9.2]: https://github.com/yutannihilation/savvy/compare/v0.9.1...v0.9.2
[v0.9.1]: https://github.com/yutannihilation/savvy/compare/v0.9.0...v0.9.1
[v0.9.0]: https://github.com/yutannihilation/savvy/compare/v0.8.14...v0.9.0
[v0.8.14]: https://github.com/yutannihilation/savvy/compare/v0.8.13...v0.8.14
[v0.8.13]: https://github.com/yutannihilation/savvy/compare/v0.8.12...v0.8.13
[v0.8.12]: https://github.com/yutannihilation/savvy/compare/v0.8.11...v0.8.12
[v0.8.11]: https://github.com/yutannihilation/savvy/compare/v0.8.10...v0.8.11
[v0.8.10]: https://github.com/yutannihilation/savvy/compare/v0.8.9...v0.8.10
[v0.8.9]: https://github.com/yutannihilation/savvy/compare/v0.8.8...v0.8.9
[v0.8.8]: https://github.com/yutannihilation/savvy/compare/v0.8.7...v0.8.8
[v0.8.7]: https://github.com/yutannihilation/savvy/compare/v0.8.6...v0.8.7
[v0.8.6]: https://github.com/yutannihilation/savvy/compare/v0.8.5...v0.8.6
[v0.8.5]: https://github.com/yutannihilation/savvy/compare/v0.8.4...v0.8.5
[v0.8.4]: https://github.com/yutannihilation/savvy/compare/v0.8.3...v0.8.4
[v0.8.3]: https://github.com/yutannihilation/savvy/compare/v0.8.2...v0.8.3
[v0.8.2]: https://github.com/yutannihilation/savvy/compare/v0.8.1...v0.8.2
[v0.8.1]: https://github.com/yutannihilation/savvy/compare/v0.8.0...v0.8.1
[v0.8.0]: https://github.com/yutannihilation/savvy/compare/v0.7.2...v0.8.0
[v0.7.2]: https://github.com/yutannihilation/savvy/compare/v0.7.1...v0.7.2
[v0.7.1]: https://github.com/yutannihilation/savvy/compare/v0.7.0...v0.7.1
[v0.7.0]: https://github.com/yutannihilation/savvy/compare/v0.6.8...v0.7.0
[v0.6.8]: https://github.com/yutannihilation/savvy/compare/v0.6.7...v0.6.8
[v0.6.7]: https://github.com/yutannihilation/savvy/compare/v0.6.6...v0.6.7
[v0.6.6]: https://github.com/yutannihilation/savvy/compare/v0.6.5...v0.6.6
[v0.6.5]: https://github.com/yutannihilation/savvy/compare/v0.6.4...v0.6.5
[v0.6.4]: https://github.com/yutannihilation/savvy/compare/v0.6.3...v0.6.4
[v0.6.3]: https://github.com/yutannihilation/savvy/compare/v0.6.2...v0.6.3
[v0.6.2]: https://github.com/yutannihilation/savvy/compare/v0.6.1...v0.6.2
[v0.6.1]: https://github.com/yutannihilation/savvy/compare/v0.6.0...v0.6.1
[v0.6.0]: https://github.com/yutannihilation/savvy/compare/v0.5.3...v0.6.0
[v0.5.3]: https://github.com/yutannihilation/savvy/compare/v0.5.2...v0.5.3
[v0.5.2]: https://github.com/yutannihilation/savvy/compare/v0.5.1...v0.5.2
[v0.5.1]: https://github.com/yutannihilation/savvy/compare/v0.5.0...v0.5.1
[v0.5.0]: https://github.com/yutannihilation/savvy/compare/v0.4.2...v0.5.0
[v0.4.2]: https://github.com/yutannihilation/savvy/compare/v0.4.1...v0.4.2
[v0.4.1]: https://github.com/yutannihilation/savvy/compare/v0.4.0...v0.4.1
[v0.4.0]: https://github.com/yutannihilation/savvy/compare/v0.3.0...v0.4.0
[v0.3.0]: https://github.com/yutannihilation/savvy/compare/v0.2.20...v0.3.0
[v0.2.20]: https://github.com/yutannihilation/savvy/compare/v0.2.19...v0.2.20
[v0.2.19]: https://github.com/yutannihilation/savvy/compare/v0.2.18...v0.2.19
[v0.2.18]: https://github.com/yutannihilation/savvy/compare/v0.2.17...v0.2.18
[v0.2.17]: https://github.com/yutannihilation/savvy/compare/v0.2.16...v0.2.17
[v0.2.16]: https://github.com/yutannihilation/savvy/compare/v0.2.15...v0.2.16
[v0.2.15]: https://github.com/yutannihilation/savvy/compare/v0.2.14...v0.2.15
[v0.2.14]: https://github.com/yutannihilation/savvy/compare/v0.2.13...v0.2.14
[v0.2.13]: https://github.com/yutannihilation/savvy/compare/v0.2.12...v0.2.13
[v0.2.12]: https://github.com/yutannihilation/savvy/compare/v0.2.11...v0.2.12
[v0.2.11]: https://github.com/yutannihilation/savvy/compare/v0.2.10...v0.2.11
[v0.2.10]: https://github.com/yutannihilation/savvy/compare/v0.2.9...v0.2.10
[v0.2.9]: https://github.com/yutannihilation/savvy/compare/v0.2.8...v0.2.9
[v0.2.8]: https://github.com/yutannihilation/savvy/compare/v0.2.7...v0.2.8
[v0.2.7]: https://github.com/yutannihilation/savvy/compare/v0.2.6...v0.2.7
[v0.2.6]: https://github.com/yutannihilation/savvy/compare/v0.2.5...v0.2.6
[v0.2.5]: https://github.com/yutannihilation/savvy/compare/v0.2.4...v0.2.5
[v0.2.4]: https://github.com/yutannihilation/savvy/compare/savvy-v0.2.2...v0.2.4
[v0.2.2]: https://github.com/yutannihilation/savvy/compare/savvy-v0.2.1...savvy-v0.2.2
