#![allow(unused_variables)]

use savvy_macro::savvy;
use savvy_macro::savvy_init;

#[savvy]
fn no_return_type(x: i32) {}

#[savvy]
fn wrong_return_type(x: i32) -> i32 {}

#[savvy]
fn wrong_type_owned_int(x: OwnedIntegerSexp) -> savvy::Result<()> {
    Ok(())
}

#[savvy]
fn wrong_type_owned_real(x: OwnedRealSexp) -> savvy::Result<()> {
    Ok(())
}

#[savvy]
fn wrong_type_owned_logical(x: OwnedLogicalSexp) -> savvy::Result<()> {
    Ok(())
}

#[savvy]
fn wrong_type_owned_string(x: OwnedStringSexp) -> savvy::Result<()> {
    Ok(())
}

#[savvy]
fn wrong_type_dllinfo(x: *mut DllInfo) -> savvy::Result<()> {
    Ok(())
}

#[savvy]
fn wrong_type_nested_option(x: Option<Option<i32>>) -> savvy::Result<()> {
    Ok(())
}

#[savvy]
fn wrong_type_option_position(x: Option<i32>, y: i32) -> savvy::Result<()> {
    Ok(())
}

#[savvy]
fn wrong_type_option_owned_int(x: Option<OwnedIntegerSexp>) -> savvy::Result<()> {
    Ok(())
}

// wrong return type

#[savvy]
fn wrong_return_type1() -> savvy::Result<String> {
    Ok(String::new())
}

#[savvy]
fn wrong_return_type2() -> savvy::Result<i32> {
    Ok(0)
}

#[savvy]
fn wrong_return_type3() -> savvy::Result<usize> {
    Ok(0)
}

#[savvy]
fn wrong_return_type4() -> savvy::Result<bool> {
    Ok(false)
}

#[savvy]
fn wrong_return_type5() -> savvy::Result<f64> {
    Ok(0.0)
}

// generic parameters are not supported
#[savvy]
struct Foo<'a>(External::Bar<'a>);

#[savvy]
struct Bar<T>(T);

#[savvy]
struct Baz<const N: usize>([i32; N]);

#[savvy]
enum GenericEnum<T> {
    A,
    B,
}

// only fieldless enums is supported
#[savvy]
enum Foo {
    A(i32),
    B(&str),
}

// discreminant is not supported
#[savvy]
enum Foo {
    A,
    B = 100,
}

// unexpected type specifications
#[savvy]
fn wrong_type_ref_slice(x: &[i32]) -> savvy::Result<()> {
    Ok(())
}

#[savvy]
fn wrong_type_ptr(x: *mut i32) -> savvy::Result<()> {
    Ok(())
}

#[savvy]
fn wrong_type_tuple(x: (i32, i32)) -> savvy::Result<()> {
    Ok(())
}

// unsupported item
#[savvy]
const FOO: i32 = 1;

#[savvy_init]
fn init_wrong_type(x: DllInfo) -> savvy::Result<()> {
    Ok(())
}

#[savvy_init]
fn init_wrong_type2(x: *const DllInfo) -> savvy::Result<()> {
    Ok(())
}

#[savvy_init]
fn init_wrong_type3(x: *mut DllInfo, y: i32) -> savvy::Result<()> {
    Ok(())
}

fn main() {}
