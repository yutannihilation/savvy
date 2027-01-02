#define R_NO_REMAP
#include <stdint.h>

#include <Rversion.h>
#include <Rinternals.h>
#include <R_ext/Altrep.h>

// Must stay in sync with `AltrepVTable` in `src/altrep/mod.rs`.
typedef struct {
    SEXP (*length)(SEXP x, R_xlen_t *out);
    SEXP (*inspect)(SEXP x, Rboolean is_materialized, Rboolean *out);
    SEXP (*materialize)(SEXP x);

    SEXP (*elt_int)(SEXP x, R_xlen_t i, int *out);
    SEXP (*elt_real)(SEXP x, R_xlen_t i, double *out);
    SEXP (*elt_raw)(SEXP x, R_xlen_t i, Rbyte *out);
    SEXP (*elt_sexp)(SEXP x, R_xlen_t i);

    SEXP (*sum)(SEXP x, Rboolean na_rm);
    SEXP (*min)(SEXP x, Rboolean na_rm);
    SEXP (*max)(SEXP x, Rboolean na_rm);
} savvy_altrep_vtable_t;

static const uintptr_t TAGGED_POINTER_MASK = (uintptr_t)1;

// Mirrors `handle_result()` in generated `init.c`: raises R errors or resumes
// R unwinds from C after Rust has returned and run all destructors.
static SEXP handle_altrep_result(SEXP res_) {
    uintptr_t res = (uintptr_t)res_;

    if ((res & TAGGED_POINTER_MASK) == 1) {
        SEXP res_aligned = (SEXP)(res & ~TAGGED_POINTER_MASK);

        if (TYPEOF(res_aligned) == CHARSXP) {
            Rf_errorcall(R_NilValue, "%s", CHAR(res_aligned));
        } else {
            R_ContinueUnwind(res_aligned);
        }
    }

    return res_;
}

static Rboolean has_valid_data1(SEXP x) {
    SEXP data1 = R_altrep_data1(x);
    return TYPEOF(data1) == EXTPTRSXP && R_ExternalPtrAddr(data1) != NULL ? TRUE : FALSE;
}

static const savvy_altrep_vtable_t *get_vtable_or_error(SEXP x) {
    SEXP data1 = R_altrep_data1(x);
    if (TYPEOF(data1) != EXTPTRSXP || R_ExternalPtrAddr(data1) == NULL) {
        Rf_errorcall(
            R_NilValue,
            "%s",
            "This external pointer is already consumed or deleted"
        );
    }

    SEXP tag = R_ExternalPtrTag(data1);
    const savvy_altrep_vtable_t *vt =
        TYPEOF(tag) == EXTPTRSXP
            ? (const savvy_altrep_vtable_t *)R_ExternalPtrAddr(tag)
            : NULL;
    if (vt == NULL) {
        Rf_errorcall(R_NilValue, "%s", "Invalid ALTREP vtable");
    }

    return vt;
}

static SEXP get_materialized_sexp_c(SEXP x) {
    const savvy_altrep_vtable_t *vt = get_vtable_or_error(x);
    SEXP data2 = R_altrep_data2(x);
    if (data2 != R_NilValue) {
        return data2;
    }

    return handle_altrep_result(vt->materialize(x));
}

// Common ALTREP methods

static R_xlen_t altrep_length_c(SEXP x) {
    const savvy_altrep_vtable_t *vt = get_vtable_or_error(x);
    SEXP data2 = R_altrep_data2(x);
    if (data2 != R_NilValue) {
        return Rf_xlength(data2);
    }

    R_xlen_t out = 0;
    handle_altrep_result(vt->length(x, &out));
    return out;
}

static Rboolean altrep_inspect_c(
    SEXP x,
    int pre,
    int deep,
    int pvec,
    void (*inspect_subtree)(SEXP, int, int, int)
) {
    (void)pre;
    (void)deep;
    (void)pvec;
    (void)inspect_subtree;

    // Return TRUE on a consumed/invalid pointer so R's fallback inspector does
    // not call LENGTH(x) and throw an error during `.Internal(inspect(x))`.
    SEXP data1 = R_altrep_data1(x);
    if (TYPEOF(data1) != EXTPTRSXP || R_ExternalPtrAddr(data1) == NULL) {
        Rprintf("<consumed ALTREP>\n");
        return TRUE;
    }

    SEXP tag = R_ExternalPtrTag(data1);
    const savvy_altrep_vtable_t *vt =
        TYPEOF(tag) == EXTPTRSXP
            ? (const savvy_altrep_vtable_t *)R_ExternalPtrAddr(tag)
            : NULL;
    if (vt == NULL || vt->inspect == NULL) {
        Rprintf("<invalid ALTREP>\n");
        return TRUE;
    }

    Rboolean is_materialized = R_altrep_data2(x) != R_NilValue ? TRUE : FALSE;
    Rboolean out = FALSE;
    handle_altrep_result(vt->inspect(x, is_materialized, &out));
    return out;
}

static SEXP altrep_duplicate_c(SEXP x, Rboolean deep_copy) {
    (void)deep_copy;
    return Rf_duplicate(get_materialized_sexp_c(x));
}

static SEXP altrep_coerce_c(SEXP x, int sexp_type) {
    return Rf_coerceVector(get_materialized_sexp_c(x), (SEXPTYPE)sexp_type);
}

static SEXP altrep_sum_c(SEXP x, Rboolean na_rm) {
    return handle_altrep_result(get_vtable_or_error(x)->sum(x, na_rm));
}

static SEXP altrep_min_c(SEXP x, Rboolean na_rm) {
    return handle_altrep_result(get_vtable_or_error(x)->min(x, na_rm));
}

static SEXP altrep_max_c(SEXP x, Rboolean na_rm) {
    return handle_altrep_result(get_vtable_or_error(x)->max(x, na_rm));
}

// Type-specific Dataptr and Elt methods

#define DEFINE_DATAPTR(PREFIX, ACCESSOR, ACCESSOR_RO)                   \
    static void *PREFIX##_dataptr_c(SEXP x, Rboolean writable) {        \
        (void)writable;                                                 \
        return ACCESSOR(get_materialized_sexp_c(x));                    \
    }                                                                   \
    static const void *PREFIX##_dataptr_or_null_c(SEXP x) {             \
        if (!has_valid_data1(x)) {                                      \
            return NULL;                                                \
        }                                                               \
        SEXP data2 = R_altrep_data2(x);                                 \
        return data2 != R_NilValue ? ACCESSOR_RO(data2) : NULL;         \
    }

#define DEFINE_SCALAR_ELT(PREFIX, RET_TY, FIELD, R_ELT, DEFAULT_VAL)    \
    static RET_TY PREFIX##_elt_c(SEXP x, R_xlen_t i) {                  \
        const savvy_altrep_vtable_t *vt = get_vtable_or_error(x);       \
        SEXP data2 = R_altrep_data2(x);                                 \
        if (data2 != R_NilValue) {                                      \
            return R_ELT(data2, i);                                     \
        }                                                               \
        RET_TY out = (DEFAULT_VAL);                                     \
        handle_altrep_result(vt->FIELD(x, i, &out));                    \
        return out;                                                     \
    }

#define DEFINE_SEXP_ELT(PREFIX, R_ELT)                                  \
    static SEXP PREFIX##_elt_c(SEXP x, R_xlen_t i) {                    \
        const savvy_altrep_vtable_t *vt = get_vtable_or_error(x);       \
        SEXP data2 = R_altrep_data2(x);                                 \
        if (data2 != R_NilValue) {                                      \
            return R_ELT(data2, i);                                     \
        }                                                               \
        return handle_altrep_result(vt->elt_sexp(x, i));                \
    }

DEFINE_DATAPTR(altinteger, INTEGER, INTEGER_RO)
DEFINE_DATAPTR(altreal, REAL, REAL_RO)
DEFINE_DATAPTR(altlogical, LOGICAL, LOGICAL_RO)
DEFINE_DATAPTR(altraw, RAW, RAW_RO)

DEFINE_SCALAR_ELT(altinteger, int, elt_int, INTEGER_ELT, NA_INTEGER)
DEFINE_SCALAR_ELT(altreal, double, elt_real, REAL_ELT, NA_REAL)
DEFINE_SCALAR_ELT(altlogical, int, elt_int, LOGICAL_ELT, NA_LOGICAL)
DEFINE_SCALAR_ELT(altraw, Rbyte, elt_raw, RAW_ELT, 0)

DEFINE_SEXP_ELT(altstring, STRING_ELT)
DEFINE_SEXP_ELT(altlist, VECTOR_ELT)

static const void *altstring_dataptr_or_null_c(SEXP x) {
    if (!has_valid_data1(x)) {
        return NULL;
    }
    SEXP data2 = R_altrep_data2(x);
    return data2 != R_NilValue ? STRING_PTR_RO(data2) : NULL;
}

static const void *altlist_dataptr_or_null_c(SEXP x) {
    if (!has_valid_data1(x)) {
        return NULL;
    }
    SEXP data2 = R_altrep_data2(x);
    if (data2 == R_NilValue) {
        return NULL;
    }
#if R_VERSION < R_Version(4, 5, 0)
    return DATAPTR_RO(data2);
#else
    return VECTOR_PTR_RO(data2);
#endif
}

void savvy_register_altrep_methods(R_altrep_class_t cls, SEXPTYPE kind) {
    R_set_altrep_Length_method(cls, altrep_length_c);
    R_set_altrep_Inspect_method(cls, altrep_inspect_c);
    R_set_altrep_Duplicate_method(cls, altrep_duplicate_c);
    R_set_altrep_Coerce_method(cls, altrep_coerce_c);

    switch (kind) {
        case INTSXP:
            R_set_altvec_Dataptr_method(cls, altinteger_dataptr_c);
            R_set_altvec_Dataptr_or_null_method(cls, altinteger_dataptr_or_null_c);
            R_set_altinteger_Elt_method(cls, altinteger_elt_c);
            R_set_altinteger_Sum_method(cls, altrep_sum_c);
            R_set_altinteger_Min_method(cls, altrep_min_c);
            R_set_altinteger_Max_method(cls, altrep_max_c);
            break;
        case REALSXP:
            R_set_altvec_Dataptr_method(cls, altreal_dataptr_c);
            R_set_altvec_Dataptr_or_null_method(cls, altreal_dataptr_or_null_c);
            R_set_altreal_Elt_method(cls, altreal_elt_c);
            R_set_altreal_Sum_method(cls, altrep_sum_c);
            R_set_altreal_Min_method(cls, altrep_min_c);
            R_set_altreal_Max_method(cls, altrep_max_c);
            break;
        case LGLSXP:
            R_set_altvec_Dataptr_method(cls, altlogical_dataptr_c);
            R_set_altvec_Dataptr_or_null_method(cls, altlogical_dataptr_or_null_c);
            R_set_altlogical_Elt_method(cls, altlogical_elt_c);
            break;
        case RAWSXP:
            R_set_altvec_Dataptr_method(cls, altraw_dataptr_c);
            R_set_altvec_Dataptr_or_null_method(cls, altraw_dataptr_or_null_c);
            R_set_altraw_Elt_method(cls, altraw_elt_c);
            break;
        case STRSXP:
            R_set_altvec_Dataptr_or_null_method(cls, altstring_dataptr_or_null_c);
            R_set_altstring_Elt_method(cls, altstring_elt_c);
            break;
        case VECSXP:
            R_set_altvec_Dataptr_or_null_method(cls, altlist_dataptr_or_null_c);
            R_set_altlist_Elt_method(cls, altlist_elt_c);
            break;
        default:
            break;
    }
}
