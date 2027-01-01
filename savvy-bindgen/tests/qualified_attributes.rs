use std::path::Path;

use savvy_bindgen::{
    generate_c_header_file, generate_c_impl_file, generate_r_impl_file, merge_parsed_results,
    parse_file,
};

#[test]
fn generates_wrappers_for_qualified_attributes() {
    let fixture =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/qualified_attributes.rs");
    let parsed = parse_file(&fixture, &[]);
    let merged = merge_parsed_results(vec![parsed]).unwrap();
    let header = generate_c_header_file(&merged);
    let init = generate_c_impl_file(&merged, "example");
    let wrappers = generate_r_impl_file(&merged, "example");

    assert!(header.contains("savvy_control__ffi"));
    assert!(header.contains("savvy_qualified__ffi"));
    assert!(wrappers.contains(".Call(savvy_qualified__impl)"));
    assert!(init.contains("savvy_initialize__impl(dll);"));
    assert!(!header.contains("unrelated"));
}

#[test]
fn removes_markers_but_keeps_other_attributes() {
    let fixture =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/qualified_attributes.rs");
    let parsed = parse_file(&fixture, &[]);
    let qualified = parsed
        .bare_fns
        .iter()
        .find(|f| f.fn_name == "qualified")
        .unwrap();
    assert_eq!(qualified.attrs.len(), 1);
    assert!(qualified.attrs[0].path().is_ident("allow"));
    assert!(parsed
        .bare_fns
        .iter()
        .find(|f| f.fn_name == "initialize")
        .unwrap()
        .attrs
        .is_empty());
    assert_eq!(parsed.structs.len(), 1);
    assert!(parsed.structs[0].attrs.is_empty());
    assert_eq!(parsed.impls.len(), 1);
    assert!(parsed.impls[0].attrs.is_empty());
    assert_eq!(parsed.enums.len(), 1);
    assert!(parsed.enums[0].attrs.is_empty());
}
