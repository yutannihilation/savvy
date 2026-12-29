# Choose the linkers used on Windows, and fill them in src/Makevars.win.
#
# Usage (called from configure.win):
#
#   Rscript tools/configure-win-linker.R <Rust target> <C compiler>
#
# Rust >= 1.101 uses native thread-local storage on x86_64-pc-windows-gnu, and
# GNU ld < 2.44 (e.g. the one of Rtools45) links it wrongly. The result is a
# DLL that crashes R with an access violation. In this case, use the linkers
# bundled with Rust instead:
#
# - the package's DLL is linked by Rtools' gcc as usual, but gcc calls
#   Rust's LLD instead of its own ld.
# - if rustc itself is the windows-gnu build, proc macros and build scripts
#   have the same problem, so cargo uses Rust's gcc to link them.
#
# cf. https://github.com/yutannihilation/savvy/issues/510

MAKEVARS <- "src/Makevars.win"

# By default, nothing is added to the link of the DLL, and cargo uses Rtools'
# gcc. Rtools doesn't have gcc in the name that cargo expects, so this needs to
# be specified explicitly.
link_flags <- ""
cargo_linker <- "x86_64-w64-mingw32.static.posix-gcc.exe"

args <- commandArgs(trailingOnly = TRUE)
target <- args[1]
cc <- args[2]

# Run a command and return the lines of its output. Return character(0) if the
# command is not available or fails.
run <- function(command) {
  tryCatch(
    suppressWarnings(system(command, intern = TRUE, ignore.stderr = TRUE)),
    error = function(e) character(0)
  )
}

# Extract the first version number (e.g. "1.101.0") from a string. Return NULL
# if there's none.
extract_version <- function(x) {
  version <- regmatches(x, regexpr("[0-9]+(\\.[0-9]+)+", x))
  if (length(version) == 0L) {
    return(NULL)
  }
  numeric_version(version)
}

# e.g. "rustc 1.101.0 (0123456789 2026-12-20)"
rustc_version <- extract_version(paste(run("rustc --version"), collapse = " "))

# e.g. "GNU ld (GNU Binutils) 2.43.1"; other linkers are not affected
ld_banner <- run(paste(cc, "-Wl,--version"))[1]
ld_version <- if (isTRUE(startsWith(ld_banner, "GNU ld"))) {
  extract_version(sub("^GNU ld( \\(.*\\))?", "", ld_banner))
}

needs_rust_linker <- identical(target, "x86_64-pc-windows-gnu") &&
  !is.null(rustc_version) && rustc_version >= "1.101" &&
  !is.null(ld_version) && ld_version < "2.44"

if (needs_rust_linker) {
  host <- sub("^host: ", "", grep("^host: ", run("rustc -vV"), value = TRUE))
  sysroot <- gsub("\\", "/", run("rustc --print sysroot"), fixed = TRUE)
  rust_bin_dir <- file.path(sysroot, "lib", "rustlib", host, "bin")

  # LLD for the package's DLL
  lld_dir <- file.path(rust_bin_dir, "gcc-ld")
  if (!isTRUE(file.exists(file.path(lld_dir, "ld.lld.exe")))) {
    cat(
      "-------------- ERROR: CONFIGURATION FAILED --------------------",
      "",
      sprintf("Rust %s requires GNU ld >= 2.44 or Rust's LLD to link this", rustc_version),
      sprintf("package, but GNU ld is %s and LLD is not found in:", ld_version),
      "",
      paste0("  ", lld_dir),
      "",
      "Please install Rust via rustup (https://www.rust-lang.org/tools/install),",
      "or use Rust 1.100 or older.",
      "",
      "---------------------------------------------------------------",
      sep = "\n"
    )
    quit(status = 1)
  }
  link_flags <- sprintf('-fuse-ld=lld "-B%s"', lld_dir)

  # gcc for proc macros and build scripts
  rust_gcc <- file.path(rust_bin_dir, "self-contained", "x86_64-w64-mingw32-gcc.exe")
  if (identical(host, target) && file.exists(rust_gcc)) {
    cargo_linker <- rust_gcc
  }

  cat(sprintf("using Rust's linker as GNU ld %s is too old for Rust %s\n", ld_version, rustc_version))
}

lines <- readLines(MAKEVARS)
lines <- gsub("@LINK_FLAGS@", link_flags, lines, fixed = TRUE)
lines <- gsub("@CARGO_LINKER@", cargo_linker, lines, fixed = TRUE)
writeLines(lines, MAKEVARS)
