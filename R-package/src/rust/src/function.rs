use savvy::{savvy, FunctionArgs, FunctionSexp, ListSexp, OwnedIntegerSexp};

#[savvy]
pub fn do_call(fun: FunctionSexp, args: ListSexp) -> savvy::Result<savvy::Sexp> {
    let args = FunctionArgs::from_list(args)?;
    let res = fun.call(args)?;
    res.into()
}

#[savvy]
pub fn call_with_args(fun: FunctionSexp) -> savvy::Result<savvy::Sexp> {
    let mut args = FunctionArgs::new();
    args.add("a", 1)?;
    args.add("b", 2.0)?;
    args.add("c", "foo")?;
    let res = fun.call(args)?;
    res.into()
}

#[savvy]
pub fn get_args(args: ListSexp) -> savvy::Result<savvy::Sexp> {
    let args = FunctionArgs::from_list(args)?;
    Ok(savvy::Sexp(args.inner()))
}

// Allocate after an R error to check that the error is still alive. This is
// called under `gctorture()`.
#[savvy]
pub fn call_and_alloc_on_error(fun: FunctionSexp) -> savvy::Result<savvy::Sexp> {
    match fun.call(FunctionArgs::new()) {
        Ok(res) => res.into(),
        Err(e) => {
            // The size is the same as the content of the unwind token. Keep all of
            // them so that they overwrite the token if it's already GC-ed.
            let _objs = (0..50)
                .map(|_| OwnedIntegerSexp::new(4))
                .collect::<savvy::Result<Vec<_>>>()?;
            Err(e)
        }
    }
}

// Swallow R errors and return the number of them.
#[savvy]
pub fn count_call_errors(fun: FunctionSexp, times: i32) -> savvy::Result<savvy::Sexp> {
    let mut n = 0;
    for _ in 0..times {
        if fun.call(FunctionArgs::new()).is_err() {
            n += 1;
        }
    }
    n.try_into()
}
