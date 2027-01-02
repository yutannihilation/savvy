use savvy::{r_println, savvy};

#[savvy]
fn fun_mod4_1_foo() -> savvy::Result<()> {
    r_println!("foo!");
    Ok(())
}
