use savvy::savvy;
use savvy_ffi::DllInfo;

#[savvy]
fn control() -> savvy::Result<()> {
    Ok(())
}

#[allow(dead_code)]
#[savvy::savvy]
fn qualified() -> savvy::Result<()> {
    Ok(())
}

#[savvy::savvy_init]
fn initialize_rel(_dll: *mut DllInfo) -> savvy::Result<()> {
    Ok(())
}

#[::savvy::savvy_init]
fn initialize(_dll: *mut DllInfo) -> savvy::Result<()> {
    Ok(())
}

#[other::savvy]
fn unrelated() {}

#[other::savvy_init]
fn unrelated_init() {}

#[savvy::other]
fn other_savvy_attr() {}

#[::savvy::savvy]
struct Example;

#[savvy::savvy]
impl Example {
    fn create() -> savvy::Result<Self> {
        Ok(Self)
    }
}

#[savvy::savvy]
enum Choice {
    First,
}

mod nested {
    #[savvy::savvy]
    fn inside_mod() -> savvy::Result<()> {
        Ok(())
    }
}
