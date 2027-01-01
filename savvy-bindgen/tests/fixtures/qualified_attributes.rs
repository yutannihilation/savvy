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

#[::savvy::savvy_init]
fn initialize(_dll: *mut DllInfo) -> savvy::Result<()> {
    Ok(())
}

#[other::savvy]
fn unrelated() {}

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
