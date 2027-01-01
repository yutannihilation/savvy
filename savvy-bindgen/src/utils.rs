/// Recognize bare markers and their canonical, optionally absolute crate paths.
pub(crate) fn is_savvy_attr(attr: &syn::Attribute, name: &str) -> bool {
    let syn::Meta::Path(path) = &attr.meta else {
        return false;
    };
    matches!(attr.style, syn::AttrStyle::Outer)
        && (path.is_ident(name)
            || (path.segments.len() == 2
                && path.segments[0].ident == "savvy"
                && path.segments[1].ident == name))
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
