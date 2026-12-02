use std::fmt::Display;

use laravel::view::minijinja::Value;

/// A DOM id for a record, following Rails' `dom_id` convention: `dom_id("post", 7)` is `post_7`.
pub fn dom_id(name: &str, id: impl Display) -> String {
    format!("{name}_{id}")
}

/// The `dom_id(name, record=none, prefix=none)` template function.
///
/// `record` may be any value with an `id` field, or the id itself. Without a record it returns
/// `new_{name}` (or `{prefix}_{name}`), and a prefix is prepended otherwise: `edit_post_7`.
pub fn template_dom_id(name: String, record: Option<Value>, prefix: Option<String>) -> String {
    let id = record
        .filter(|record| !record.is_undefined() && !record.is_none())
        .map(|record| match record.get_attr("id") {
            Ok(id) if !id.is_undefined() => id,
            _ => record,
        });

    match (id, prefix) {
        (Some(id), Some(prefix)) => format!("{prefix}_{}", dom_id(&name, id)),
        (Some(id), None) => dom_id(&name, id),
        (None, prefix) => format!("{}_{name}", prefix.as_deref().unwrap_or("new")),
    }
}
