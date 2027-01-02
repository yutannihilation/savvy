use savvy::{r_println, savvy};

#[savvy]
fn fun_mod5() -> savvy::Result<()> {
    r_println!("foo!");
    Ok(())
}
