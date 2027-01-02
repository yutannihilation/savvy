mod parse_manifest;
mod utils;

use parse_manifest::*;
use savvy_bindgen::generate_cleanup_win;
use savvy_bindgen::generate_configure_win;
use savvy_bindgen::generate_needs_rust_linker;
use utils::*;

use async_process::Stdio;
use savvy_bindgen::generate_test_code;
use savvy_bindgen::merge_parsed_results;
use savvy_bindgen::read_file;

use std::collections::VecDeque;
use std::io::Write;

use clap::{Parser, Subcommand};

use std::path::Path;
use std::path::PathBuf;

use futures_lite::{io::BufReader, prelude::*};

use savvy_bindgen::{
    generate_c_header_file, generate_c_impl_file, generate_cargo_toml, generate_cleanup,
    generate_config_toml, generate_configure, generate_example_lib_rs, generate_gitignore,
    generate_makevars_in, generate_makevars_win_in, generate_r_impl_file, generate_win_def,
    ChildMod, ChildModKind, ParsedResult,
};

/// Generate C bindings and R bindings for a Rust library
#[derive(Parser, Debug)]
#[command(about, version, long_about = None)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand, Debug)]
enum Commands {
    /// Update wrappers in an R package
    Update {
        /// Path to the root of an R package
        r_pkg_dir: PathBuf,

        /// Path to the root of Rust sources
        rust_dir: Option<PathBuf>,
    },

    /// Init savvy-powered Rust crate in an R package
    Init {
        /// Path to the root of an R package
        r_pkg_dir: PathBuf,
    },

    /// Run tests within an R session
    Test {
        /// Path to the root of the Rust crate (default: .)
        crate_dir: Option<PathBuf>,

        /// Path to the cache directory for placing a temporary R package for
        /// testing (default: <OS's cache dir>/savvy-cli-test/<crate name>)
        #[arg(long)]
        cache_dir: Option<PathBuf>,

        /// Features to use for testing
        #[arg(long)]
        features: Vec<String>,
    },

    /// Extract doctests and test modules
    ExtractTests {
        /// Path to the root of the Rust crate (default: .)
        crate_dir: Option<PathBuf>,
    },
}

struct PackageDescription {
    package_name: String,
    has_sysreq: bool,
}

impl PackageDescription {
    fn package_name_for_rust(&self) -> String {
        to_snake_case(&self.package_name)
    }

    fn package_name_for_r(&self) -> String {
        self.package_name.clone()
    }
}

// Parse DESCRIPTION file and get the package name in a dirty way
fn parse_description(path: &Path) -> PackageDescription {
    let content = savvy_bindgen::read_file(path);
    let mut package_name_orig = "";
    let mut has_sysreq = false;

    for line in content.lines() {
        if line.starts_with("Package") {
            let mut s = line.split(':');
            s.next();
            if let Some(rhs) = s.next() {
                package_name_orig = rhs.trim();
            }
        }

        if line.starts_with("SystemRequirements") {
            has_sysreq = true;
        }
    }

    if package_name_orig.is_empty() {
        eprintln!(
            "
{} is not an R package root.
",
            path.to_string_lossy()
        );
        std::process::exit(4);
    }

    if package_name_orig.contains('.') {
        let package_name_new = dot_containing_to_camel_case(package_name_orig);
        eprintln!(
            r#"
savvy doesn't support a package name with "." ({package_name_orig}).
Please consider renaming it to "{package_name_new}".
"#,
        );
        std::process::exit(5);
    }

    PackageDescription {
        package_name: package_name_orig.to_string(),
        has_sysreq,
    }
}

const PATH_DESCRIPTION: &str = "DESCRIPTION";
const PATH_NAMESPACE: &str = "NAMESPACE";
const PATH_MAKEVARS_IN: &str = "src/Makevars.in";
const PATH_CONFIGURE: &str = "configure";
const PATH_CLEANUP: &str = "cleanup";
const PATH_MAKEVARS_WIN_IN: &str = "src/Makevars.win.in";
const PATH_CONFIGURE_WIN: &str = "configure.win";
const PATH_NEEDS_RUST_LINKER: &str = "tools/needs-rust-linker.R";
const PATH_CLEANUP_WIN: &str = "cleanup.win";
const PATH_GITIGNORE: &str = "src/.gitignore";
const PATH_C_IMPL: &str = "src/init.c";
const PATH_R_BUILDIGNORE: &str = ".Rbuildignore";

const PATH_DEFAULT_RUST_DIR: &str = "src/rust";

struct RustDirPaths {
    rust_dir: PathBuf,
}

impl RustDirPaths {
    fn new(rust_dir: PathBuf) -> Self {
        Self { rust_dir }
    }

    fn src_dir(&self) -> PathBuf {
        self.rust_dir.join("src")
    }

    fn dot_cargo_dir(&self) -> PathBuf {
        self.rust_dir.join(".cargo")
    }

    fn cargo_toml(&self) -> PathBuf {
        self.rust_dir.join("Cargo.toml")
    }

    fn config_toml(&self) -> PathBuf {
        self.rust_dir.join(".cargo/config.toml")
    }

    fn lib_rs(&self) -> PathBuf {
        self.rust_dir.join("src/lib.rs")
    }

    fn c_header(&self) -> PathBuf {
        self.rust_dir.join("api.h")
    }
}

// In order to let users override the functions provided by the savvy framework
// (e.g. print() method for enum), this wrapper file needs to be loaded first,
// so add `000` at the head.
const PATH_R_IMPL: &str = "R/000-wrappers.R";

fn get_pkg_metadata(path: &Path) -> PackageDescription {
    if !path.exists() {
        eprintln!("{} does not exist", path.to_string_lossy());
        std::process::exit(1);
    }

    if !path.is_dir() {
        eprintln!("{} is not a directory", path.to_string_lossy());
        std::process::exit(1);
    }

    parse_description(&path.join(PATH_DESCRIPTION))
}

fn write_file_inner(path: &Path, contents: &str, open_opts: std::fs::OpenOptions) {
    let path_str = path.to_string_lossy();
    println!("Writing {}", path_str);

    open_opts
        .open(path)
        .unwrap_or_else(|_| panic!("Failed to open {}", path_str))
        // Note: even if all the files are LF, it seems GitHub ACtions CI checks
        // it out as CRLF, so replace CRLF to LF here just to make sure.
        .write_all(contents.replace("\r\n", "\n").as_bytes())
        .unwrap_or_else(|_| panic!("Failed to write {}", path_str));
}

fn write_file(path: &Path, content: &str) {
    let mut opts = std::fs::OpenOptions::new();
    opts.create(true).write(true).truncate(true);
    write_file_inner(path, content, opts);
}

fn append_file(path: &Path, contents: &str) {
    let mut opts = std::fs::OpenOptions::new();
    opts.append(true);
    write_file_inner(path, contents, opts);
}

#[cfg(unix)]
fn set_executable(paths: &[&Path]) {
    use std::os::unix::fs::PermissionsExt;
    for path in paths {
        let path_str = path.to_string_lossy();
        println!("Setting {} as executable", path_str);

        let mut perm = std::fs::metadata(path).unwrap().permissions();
        perm.set_mode(0o755);
        std::fs::set_permissions(path, perm).unwrap();
    }
}

#[cfg(not(unix))]
fn set_executable(paths: &[&Path]) {
    let path_str = paths
        .iter()
        .map(|p| p.to_string_lossy())
        .collect::<Vec<_>>()
        .join(" ");
    eprintln!(
        "
### Warning ###################################################################

On Windows, please manually run `git update-index --add --chmod=+x {path_str}`
to set the configure script as executable

###############################################################################
"
    );
}

struct QueueEntry {
    path: PathBuf,
    mod_path: Vec<String>,
    is_mod_rs: bool,
    ancestors: Vec<PathBuf>,
}

enum ResolvedMod {
    Found {
        path: PathBuf,
        is_mod_rs: bool,
    },
    NotFound(String),
    Ambiguous {
        file_path: PathBuf,
        mod_rs_path: PathBuf,
    },
}

fn resolve_child_mod(child: &ChildMod) -> ResolvedMod {
    match &child.kind {
        ChildModKind::ExplicitPath(path) => {
            if path.is_file() {
                ResolvedMod::Found {
                    path: path.clone(),
                    is_mod_rs: true,
                }
            } else {
                ResolvedMod::NotFound(path.to_string_lossy().into_owned())
            }
        }
        ChildModKind::Implicit { dir, name } => {
            // There can be two patterns for a module named "bar":
            //
            // - <dir>/bar.rs
            // - <dir>/bar/mod.rs
            let file_path = dir.join(format!("{name}.rs"));
            let mod_rs_path = dir.join(name).join("mod.rs");

            match (file_path.is_file(), mod_rs_path.is_file()) {
                (true, false) => ResolvedMod::Found {
                    path: file_path,
                    is_mod_rs: false,
                },
                (false, true) => ResolvedMod::Found {
                    path: mod_rs_path,
                    is_mod_rs: true,
                },
                (true, true) => ResolvedMod::Ambiguous {
                    file_path,
                    mod_rs_path,
                },
                (false, false) => ResolvedMod::NotFound(format!(
                    "{} or {}",
                    file_path.to_string_lossy(),
                    mod_rs_path.to_string_lossy(),
                )),
            }
        }
    }
}

fn parse_crate(lib_rs: &Path, crate_name: &str) -> Vec<ParsedResult> {
    let mut parsed: Vec<ParsedResult> = Vec::new();

    if !lib_rs.is_file() {
        eprintln!("{} doesn't exist!", lib_rs.to_string_lossy());
        std::process::exit(1);
    }

    let mut queue = VecDeque::from([QueueEntry {
        path: lib_rs.to_path_buf(),
        mod_path: vec![crate_name.replace('-', "_")],
        is_mod_rs: true,
        ancestors: Vec::new(),
    }]);

    while let Some(entry) = queue.pop_front() {
        let canonical = std::fs::canonicalize(&entry.path).unwrap_or_else(|_| entry.path.clone());
        if entry.ancestors.contains(&canonical) {
            continue;
        }

        eprintln!("Parsing {}", entry.path.to_string_lossy());

        let result = savvy_bindgen::parse_file(&entry.path, &entry.mod_path, entry.is_mod_rs);

        let mut next_ancestors = entry.ancestors;
        next_ancestors.push(canonical);

        // If the file has `mod` declarations, resolve and add their files to the queue.
        for child in &result.child_mods {
            match resolve_child_mod(child) {
                ResolvedMod::Found { path, is_mod_rs } => {
                    queue.push_back(QueueEntry {
                        path,
                        mod_path: child.mod_path.clone(),
                        is_mod_rs,
                        ancestors: next_ancestors.clone(),
                    });
                }
                ResolvedMod::NotFound(expected) => {
                    eprintln!(
                        "[WARN] Skipping module `{}`: file not found ({expected})",
                        child.mod_path.join("::")
                    );
                }
                ResolvedMod::Ambiguous {
                    file_path,
                    mod_rs_path,
                } => {
                    eprintln!(
                        "File for module `{}` found at both {} and {}",
                        child.mod_path.join("::"),
                        file_path.to_string_lossy(),
                        mod_rs_path.to_string_lossy(),
                    );
                    std::process::exit(1);
                }
            }
        }

        parsed.push(result);
    }
    parsed
}

fn tweak_r_buildignore(path: &Path) {
    let ignores = [
        r#"^src/rust/\.cargo$"#,
        "^src/rust/target$",
        "^src/Makevars$",
        r#"^src/Makevars\.win$"#,
    ];
    let r_buildignore = path.join(PATH_R_BUILDIGNORE);
    if !r_buildignore.exists() {
        write_file(&r_buildignore, &format!("{}\n", ignores.join("\n")));
    } else {
        let content = read_file(&r_buildignore);
        let rest = ignores
            .into_iter()
            .filter(|&i| !content.contains(i))
            .collect::<Vec<&str>>()
            .join("\n");
        if !rest.is_empty() {
            append_file(&r_buildignore, &format!("\n{rest}\n"));
        }
    }
}

fn update(path: &Path, rust_dir: &Option<PathBuf>) {
    let pkg_metadata = get_pkg_metadata(path);
    let pkg_name = &pkg_metadata.package_name_for_r();
    let rust_paths = RustDirPaths::new(match rust_dir {
        Some(rust_dir) => rust_dir.to_path_buf(),
        None => path.join(PATH_DEFAULT_RUST_DIR),
    });
    let manifest = Manifest::new(&rust_paths.cargo_toml(), &[]);

    let parsed = parse_crate(&rust_paths.lib_rs(), &manifest.crate_name);

    let merged = match merge_parsed_results(parsed) {
        Ok(merged) => merged,
        Err(parse_errors) => {
            let details = parse_errors
                .iter()
                .map(|e| format!("  - {e}"))
                .collect::<Vec<String>>()
                .join("\n");

            eprintln!("Failed to parse files:\n{details}");
            std::process::exit(1);
        }
    };

    write_file(&rust_paths.c_header(), &generate_c_header_file(&merged));
    // Note: for convenience, copy api.h to the R package directory. Otherwise,
    // we need to tweak the path in init.c. Probably, this is easier than
    // struggling with the path problems...
    if rust_dir.is_some() {
        let default_rust_dir = path.join(PATH_DEFAULT_RUST_DIR);
        let default_rust_paths = RustDirPaths::new(default_rust_dir.clone());

        if !default_rust_dir.exists() {
            std::fs::create_dir_all(default_rust_dir)
                .expect("Failed to create default Rust directory");
        }

        write_file(
            &default_rust_paths.c_header(),
            &generate_c_header_file(&merged),
        );
    }

    write_file(
        &path.join(PATH_C_IMPL),
        &generate_c_impl_file(&merged, pkg_name),
    );

    write_file(
        &path.join(PATH_R_IMPL),
        &generate_r_impl_file(&merged, pkg_name),
    );
    tweak_r_buildignore(path);
}

fn init(path: &Path, skip_update: bool) {
    let pkg_metadata = get_pkg_metadata(path);

    if path.join("src").exists() {
        eprintln!("Aborting because `src` dir already exists.");
        return;
    }

    let rust_paths = RustDirPaths::new(path.join(PATH_DEFAULT_RUST_DIR));

    std::fs::create_dir_all(rust_paths.src_dir()).expect("Failed to create src dir");
    std::fs::create_dir_all(rust_paths.dot_cargo_dir()).expect("Failed to create .cargo dir");

    write_file(
        &rust_paths.cargo_toml(),
        &generate_cargo_toml(
            &pkg_metadata.package_name_for_rust(),
            r#"[dependencies]
savvy = "*""#,
        ),
    );
    write_file(&rust_paths.config_toml(), &generate_config_toml());
    write_file(&rust_paths.lib_rs(), &generate_example_lib_rs());

    write_file(
        &path.join(PATH_MAKEVARS_IN),
        &generate_makevars_in(&pkg_metadata.package_name_for_rust()),
    );
    write_file(&path.join(PATH_CONFIGURE), &generate_configure());
    write_file(&path.join(PATH_CLEANUP), &generate_cleanup());

    write_file(
        &path.join(format!(
            "src/{}-win.def",
            &pkg_metadata.package_name_for_r()
        )),
        &generate_win_def(&pkg_metadata.package_name_for_r()),
    );
    write_file(
        &path.join(PATH_MAKEVARS_WIN_IN),
        &generate_makevars_win_in(&pkg_metadata.package_name_for_rust()),
    );
    write_file(&path.join(PATH_CONFIGURE_WIN), &generate_configure_win());
    std::fs::create_dir_all(path.join("tools")).expect("Failed to create tools dir");
    write_file(
        &path.join(PATH_NEEDS_RUST_LINKER),
        &generate_needs_rust_linker(),
    );
    write_file(&path.join(PATH_CLEANUP_WIN), &generate_cleanup_win());

    // This doesn't work on Windows!
    set_executable(&[
        &path.join(PATH_CONFIGURE),
        &path.join(PATH_CONFIGURE_WIN),
        &path.join(PATH_CLEANUP),
        &path.join(PATH_CLEANUP_WIN),
    ]);

    write_file(&path.join(PATH_GITIGNORE), &generate_gitignore());

    if pkg_metadata.has_sysreq {
        eprintln!(
            "
### Warning ###################################################################

\"SystemRequirements\" field already exists.
Please make sure \"Cargo (Rust's package manager), rustc\" is included.

###############################################################################

"
        )
    } else {
        append_file(
            &path.join(PATH_DESCRIPTION),
            // cf. https://cran.r-project.org/web/packages/using_rust.html
            "SystemRequirements: Cargo (Rust's package manager), rustc\n",
        );
    }

    if !skip_update {
        update(path, &None);
    }
}

fn extract_tests(path: &Path, crate_name: &str) -> String {
    let parsed_results = parse_crate(path, crate_name);
    generate_test_code(&parsed_results)
}

fn create_empty_r_pkg(r_pkg_dir: &Path) -> std::io::Result<()> {
    let r_dir = r_pkg_dir.join("R");
    let namespace = r_pkg_dir.join(PATH_NAMESPACE);
    let description = r_pkg_dir.join(PATH_DESCRIPTION);

    // Create a minimal empty R package

    std::fs::create_dir_all(r_dir)?;

    std::fs::File::create(namespace)?;

    write_file(
        &description,
        "Package: SavvyRPkgForExtractedTests
Version: 0.0.0
Encoding: UTF-8
",
    );

    // Add files necessary for savvy

    if !r_pkg_dir.join("src").exists() {
        init(r_pkg_dir, true);
    }

    Ok(())
}

async fn run_test(
    tests: String,
    manifest: &mut Manifest,
    tmp_r_pkg_dir: &Path,
) -> std::io::Result<()> {
    eprintln!(
        "\nUsing {} as the cache dir for testing...\n",
        tmp_r_pkg_dir.to_string_lossy()
    );
    create_empty_r_pkg(tmp_r_pkg_dir)?;

    // Inject the test code into lib.rs and add necessary dependencies into the crate.

    let pkg = get_pkg_metadata(tmp_r_pkg_dir);
    let rust_pkg_name = pkg.package_name_for_rust();
    let r_pkg_name = pkg.package_name_for_r();
    let rust_dir = tmp_r_pkg_dir.join(PATH_DEFAULT_RUST_DIR);
    let rust_paths = RustDirPaths::new(rust_dir.clone());

    write_file(
        &rust_paths.cargo_toml(),
        &generate_cargo_toml(
            &rust_pkg_name,
            // Cargo.toml is located at <crate dir>/.savvy/temporary-R-package-for-tests/src/rust/Cargo.toml
            &manifest.dependencies.to_string(),
        ),
    );
    // Since this can be within the workspace of a Rust package, clarify this is
    // not the part of it, otherwise the compilation will fail.
    append_file(&rust_paths.cargo_toml(), "[workspace]\n");

    write_file(&rust_paths.lib_rs(), &tests);

    // Generate wrapper files
    update(tmp_r_pkg_dir, &Some(rust_dir));

    let wrapper_r = tmp_r_pkg_dir.join(PATH_R_IMPL);
    let wrapper_r_str = canonicalize(&wrapper_r)?;
    let tmp_r_pkg_dir_str = canonicalize(tmp_r_pkg_dir)?;

    let tmp_r_script = tmp_r_pkg_dir.join("savvy-extracted-tests.R");
    write_file(
        &tmp_r_script,
        &format!(
            r###"
# Check if necessary package is installed
if (!"pkgbuild" %in% rownames(installed.packages())) {{
  stop("Please install the pkgbuild package to run tests\n", call. = FALSE)
}}

# Compile
pkgbuild::compile_dll("{tmp_r_pkg_dir_str}")

# Load the DLL
dll_file <- file.path("{tmp_r_pkg_dir_str}", "src", sprintf("%s%s", "{r_pkg_name}", .Platform$dynlib.ext))
dll <- dyn.load(dll_file)

# The wrapper R functions refer to the native routines by symbol objects, which
# useDynLib(pkg, .registration = TRUE) defines when the package is installed.
# As the DLL is loaded directly here, define the same objects by hand. Note that
# looking up a routine by name doesn't work because of R_forceSymbols().
symbols <- list2env(getDLLRegisteredRoutines(dll)$.Call)

# Load the wrapper R functions into an environment
e <- new.env(parent = symbols)
source("{wrapper_r_str}", local = e)

# Run test functions
for (f in ls(e, pattern = "^test_")) {{
  f <- get(f, e, inherits = FALSE)
  f()
}}

cat("test result: ok\n")
"###
        ),
    );

    eprintln!("\n--------------------------------------------\n");

    let mut cmd = async_process::Command::new("R")
        .args(["-q", "--no-echo", "-f", &tmp_r_script.to_string_lossy()])
        .stdout(Stdio::piped())
        .spawn()?;

    let mut lines = BufReader::new(cmd.stdout.take().unwrap()).lines();

    while let Some(line) = lines.next().await {
        eprintln!("{}", line?);
    }

    let output = cmd.output().await?;

    if !output.status.success() {
        eprintln!("Test failed with status code {}", output.status);
        std::process::exit(1);
    }

    Ok(())
}

fn main() {
    let cli = Cli::parse();

    match cli.command {
        Commands::Update {
            r_pkg_dir,
            rust_dir,
        } => update(&r_pkg_dir, &rust_dir),
        Commands::Init { r_pkg_dir } => init(&r_pkg_dir, false),
        Commands::Test {
            crate_dir,
            cache_dir,
            features,
        } => {
            // Use the current dir as default
            let crate_dir = crate_dir.unwrap_or(".".into());
            let mut manifest = Manifest::new(&crate_dir.join("Cargo.toml"), &features);

            if !manifest.crate_types.iter().any(|s| s == "lib") {
                eprintln!(
                    r#"To run `savvy-cli test`, please add "lib" to the crate-type.

    [lib]
    crate-type = ["staticlib", "lib"]
                               ^^^^^
"#
                );
                std::process::exit(1);
            }

            // Use the OS's cache dir as default
            let cache_dir = match (cache_dir, dirs::cache_dir()) {
                (Some(p), _) => p,
                (None, Some(p)) => p.join("savvy-cli-test").join(&manifest.crate_name),
                (None, None) => {
                    eprintln!("No cache dir is available");
                    std::process::exit(1);
                }
            };

            let tests = extract_tests(&crate_dir.join("src/lib.rs"), &manifest.crate_name);
            match futures_lite::future::block_on(run_test(tests, &mut manifest, &cache_dir)) {
                Ok(_) => {}
                Err(e) => match e.kind() {
                    std::io::ErrorKind::NotFound => {
                        eprintln!("`R` is not found on PATH. Please add R to PATH.");
                        std::process::exit(1);
                    }
                    _ => {
                        panic!("{e:#?}");
                    }
                },
            }
        }
        Commands::ExtractTests { crate_dir } => {
            let dir = crate_dir.unwrap_or(".".into());
            let manifest = Manifest::new(&dir.join("Cargo.toml"), &[]);
            let tests = extract_tests(&dir.join("src/lib.rs"), &manifest.crate_name);
            println!("{tests}");
        }
    }
}
