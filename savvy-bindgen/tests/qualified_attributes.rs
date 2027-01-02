use std::path::Path;

use savvy_bindgen::{
    generate_c_header_file, generate_c_impl_file, merge_parsed_results, parse_file, SavvyParseError,
};

#[test]
fn errors_on_qualified_savvy_attributes_with_fix_suggestion() {
    let fixture =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/qualified_attributes.rs");
    let location = fixture.to_string_lossy().to_string();
    let parsed = parse_file(&fixture, &[]);

    // Only the bare #[savvy] control function is collected as a valid item.
    assert_eq!(parsed.bare_fns.len(), 1);
    assert_eq!(parsed.bare_fns[0].fn_name, "control");
    assert!(parsed.structs.is_empty());
    assert!(parsed.impls.is_empty());
    assert!(parsed.enums.is_empty());

    let errors = merge_parsed_results(vec![parsed])
        .err()
        .expect("qualified savvy attributes should produce parse errors");

    assert_eq!(
        errors,
        vec![
            SavvyParseError::QualifiedSavvyAttr {
                attr: "savvy::savvy".to_string(),
                suggested: "savvy".to_string(),
                label: "fn qualified".to_string(),
                location: location.clone(),
            },
            SavvyParseError::QualifiedSavvyAttr {
                attr: "savvy::savvy_init".to_string(),
                suggested: "savvy_init".to_string(),
                label: "fn initialize_rel".to_string(),
                location: location.clone(),
            },
            SavvyParseError::QualifiedSavvyAttr {
                attr: "::savvy::savvy_init".to_string(),
                suggested: "savvy_init".to_string(),
                label: "fn initialize".to_string(),
                location: location.clone(),
            },
            SavvyParseError::QualifiedSavvyAttr {
                attr: "::savvy::savvy".to_string(),
                suggested: "savvy".to_string(),
                label: "struct Example".to_string(),
                location: location.clone(),
            },
            SavvyParseError::QualifiedSavvyAttr {
                attr: "savvy::savvy".to_string(),
                suggested: "savvy".to_string(),
                label: "impl Example".to_string(),
                location: location.clone(),
            },
            SavvyParseError::QualifiedSavvyAttr {
                attr: "savvy::savvy".to_string(),
                suggested: "savvy".to_string(),
                label: "enum Choice".to_string(),
                location: location.clone(),
            },
            SavvyParseError::QualifiedSavvyAttr {
                attr: "savvy::savvy".to_string(),
                suggested: "savvy".to_string(),
                label: "fn inside_mod".to_string(),
                location: location.clone(),
            },
        ]
    );

    assert_eq!(
        errors[0].to_string(),
        format!(
            "Qualified attribute `#[savvy::savvy]` on `fn qualified` (in {location}) is not supported. Import it with `use savvy::savvy;` and use `#[savvy]` instead."
        )
    );
    assert_eq!(
        errors[2].to_string(),
        format!(
            "Qualified attribute `#[::savvy::savvy_init]` on `fn initialize` (in {location}) is not supported. Import it with `use savvy::savvy_init;` and use `#[savvy_init]` instead."
        )
    );
}

#[test]
fn ignores_unrelated_qualified_attributes() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/unrelated_qualified_attributes.rs");
    let parsed = parse_file(&fixture, &[]);
    let merged = merge_parsed_results(vec![parsed]).unwrap();
    let header = generate_c_header_file(&merged);
    let init = generate_c_impl_file(&merged, "example");

    assert!(header.contains("savvy_control__ffi"));
    assert!(init.contains("savvy_initialize__impl(dll);"));
    assert!(!header.contains("unrelated"));
    assert!(!header.contains("other_savvy_attr"));
}
