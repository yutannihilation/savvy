// To test that argument names can match function names, `self__`, and internal
// generated identifiers without causing compile errors.
// cf. https://github.com/yutannihilation/savvy/issues/80

use savvy::{savvy, ListSexp};

#[savvy]
fn args(args: ListSexp) -> savvy::Result<savvy::Sexp> {
    Ok(args.into())
}

#[savvy]
fn args__(args: i32, args_: i32) -> savvy::Result<savvy::Sexp> {
    (args + args_).try_into()
}

#[savvy]
fn r#in(r#in: i32) -> savvy::Result<savvy::Sexp> {
    r#in.try_into()
}

#[savvy]
fn conflict_internal_names(
    orig_hook: i32,
    result: i32,
    savvy_conflict_internal_names_inner: i32,
) -> savvy::Result<savvy::Sexp> {
    (orig_hook + result + savvy_conflict_internal_names_inner).try_into()
}

#[savvy]
struct ArgConflictStruct {}

#[savvy]
impl ArgConflictStruct {
    fn new() -> Self {
        Self {}
    }

    fn self_arg(&self, self__: i32, self_arg: i32) -> savvy::Result<savvy::Sexp> {
        (self__ + self_arg).try_into()
    }
}
