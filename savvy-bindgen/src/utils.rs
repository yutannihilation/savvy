/// Recognize a qualified `savvy` attribute such as `#[savvy::savvy]`,
/// `#[::savvy::savvy]`, `#[savvy::savvy_init]`, or `#[::savvy::savvy_init]`.
///
/// Returns `(used_path, bare_name)` when matched, e.g. `("savvy::savvy", "savvy")`
/// or `("::savvy::savvy_init", "savvy_init")`.
pub(crate) fn find_qualified_savvy_attr(attr: &syn::Attribute) -> Option<(String, &'static str)> {
    if !matches!(attr.style, syn::AttrStyle::Outer) {
        return None;
    }
    let syn::Meta::Path(path) = &attr.meta else {
        return None;
    };
    if path.segments.len() != 2 || path.segments[0].ident != "savvy" {
        return None;
    }
    if !path.segments[0].arguments.is_none() || !path.segments[1].arguments.is_none() {
        return None;
    }
    let bare_name = if path.segments[1].ident == "savvy" {
        "savvy"
    } else if path.segments[1].ident == "savvy_init" {
        "savvy_init"
    } else {
        return None;
    };
    let prefix = if path.leading_colon.is_some() {
        "::"
    } else {
        ""
    };
    Some((format!("{prefix}savvy::{bare_name}"), bare_name))
}

pub fn extract_docs(attrs: &[syn::Attribute]) -> Vec<String> {
    attrs
        .iter()
        .filter_map(|attr| {
            match &attr.meta {
                syn::Meta::NameValue(nv) => {
                    // Doc omments are transformed into the form of `#[doc =
                    // r"comment"]` before macros are expanded.
                    // cf., https://docs.rs/syn/latest/syn/struct.Attribute.html#doc-comments
                    if nv.path.is_ident("doc") {
                        match &nv.value {
                            syn::Expr::Lit(syn::ExprLit {
                                lit: syn::Lit::Str(doc),
                                ..
                            }) => Some(doc.value()),
                            _ => None,
                        }
                    } else {
                        None
                    }
                }
                _ => None,
            }
        })
        .collect()
}

pub(crate) fn add_indent(x: &str, indent: usize) -> String {
    x.lines()
        .map(|x| format!("{:indent$}{x}", "", indent = indent))
        .collect::<Vec<String>>()
        .join("\n")
}
