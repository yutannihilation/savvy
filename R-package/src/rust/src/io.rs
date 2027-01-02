use savvy::{r_eprint, r_eprintln, r_print, r_println, savvy};

#[savvy]
fn print_empty() -> savvy::Result<()> {
    r_print!();
    Ok(())
}

#[savvy]
fn println_empty() -> savvy::Result<()> {
    r_println!();
    Ok(())
}

#[savvy]
fn print_lines() -> savvy::Result<()> {
    r_print!("first");
    r_println!();
    r_println!("second");
    Ok(())
}

#[savvy]
fn eprint_empty() -> savvy::Result<()> {
    r_eprint!();
    Ok(())
}

#[savvy]
fn eprintln_empty() -> savvy::Result<()> {
    r_eprintln!();
    Ok(())
}

#[savvy]
fn eprint_lines() -> savvy::Result<()> {
    r_eprint!("first");
    r_eprintln!();
    r_eprintln!("second");
    Ok(())
}

#[savvy]
fn print_in_match(kind: i32) -> savvy::Result<()> {
    match kind {
        0 => r_print!(),
        1 => r_println!(),
        2 => r_eprint!(),
        _ => r_eprintln!(),
    }
    Ok(())
}
