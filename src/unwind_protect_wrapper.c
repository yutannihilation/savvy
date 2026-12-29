#include <setjmp.h>
#include <stdint.h>

#include <Rinternals.h>

void not_so_long_jump(void *jmpbuf, Rboolean jump) {
    if (jump == TRUE) {
        longjmp(*(jmp_buf *)jmpbuf, 1);
    }
}

SEXP unwind_protect_impl(SEXP (*fun)(void *data), void *data) {
    SEXP token = R_MakeUnwindCont();
    PROTECT(token);

    SEXP res;
    jmp_buf jmpbuf;
    if (setjmp(jmpbuf)) {
        // Return the token with the tag
        res = (SEXP)((uintptr_t)token | 1);
    } else {
        res = R_UnwindProtect(fun, data, not_so_long_jump, &jmpbuf, token);
    }

    // On a jump, R_UnwindProtect() restores the protection stack to the state
    // when it was called, so this pops the token in both cases. The caller has to
    // protect the result before any other allocation.
    UNPROTECT(1);
    return res;
}
