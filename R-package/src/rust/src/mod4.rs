mod mod4_1;

use savvy::{r_println, savvy};

#[savvy]
fn fun_mod4() -> savvy::Result<()> {
    r_println!("foo!");
    Ok(())
}
