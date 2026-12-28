use std::fs;
use std::path::PathBuf;
use std::process::Command;

struct TestPackage(PathBuf);

impl Drop for TestPackage {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn update_ignores_packaged_field_in_description() {
    let path = std::env::temp_dir().join(format!("savvy-description-{}", std::process::id()));
    fs::create_dir(&path).unwrap();
    let package = TestPackage(path);
    let root = &package.0;
    fs::create_dir_all(root.join("src/rust/src")).unwrap();
    fs::create_dir(root.join("R")).unwrap();
    fs::write(
        root.join("src/rust/Cargo.toml"),
        "[package]\nname = \"examplepackage\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    fs::write(root.join("src/rust/src/lib.rs"), "").unwrap();

    for description in [
        "Package: examplepackage\n",
        "Package: examplepackage\nPackaged: 2026-01-01 10:00:00 UTC; someone\n",
    ] {
        fs::write(root.join("DESCRIPTION"), description).unwrap();
        let output = Command::new(env!("CARGO_BIN_EXE_savvy-cli"))
            .arg("update")
            .arg(root)
            .output()
            .unwrap();
        assert!(output.status.success(), "{:?}", output);
        let c = fs::read_to_string(root.join("src/init.c")).unwrap();
        let r = fs::read_to_string(root.join("R/000-wrappers.R")).unwrap();
        assert!(c.contains("void R_init_examplepackage(DllInfo *dll)"), "{c}");
        assert!(r.contains("@useDynLib examplepackage, .registration = TRUE"), "{r}");
    }
}
