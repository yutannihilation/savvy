use savvy::{savvy, savvy_init};
use savvy_ffi::DllInfo;

#[savvy]
fn control() -> savvy::Result<()> {
    Ok(())
}

#[savvy_init]
fn initialize(_dll: *mut DllInfo) -> savvy::Result<()> {
    Ok(())
}

#[other::savvy]
fn unrelated() {}

#[other::savvy_init]
fn unrelated_init() {}

#[savvy::other]
fn other_savvy_attr() {}
