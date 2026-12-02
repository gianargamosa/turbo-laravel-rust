use std::borrow::Cow;

/// What a [`TurboStream`](crate::TurboStream) acts on: one element by id, or every element
/// matching a CSS selector.
///
/// You rarely name this type. Pass an id as a string, or a [`Selector`]:
///
/// ```ignore
/// TurboStream::remove("comment_7")                 // the element with id `comment_7`
/// TurboStream::remove(turbo::dom_id("comment", 7)) // the same
/// TurboStream::remove(Selector::new(".flash"))     // every element matching `.flash`
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Target(pub(crate) Kind);

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum Kind {
    Id(String),
    Selector(String),
}

/// A CSS selector, for streams that act on every matching element.
///
/// ```ignore
/// TurboStream::update(Selector::new(".unread-count")).html(Html::raw("0"))
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Selector(String);

impl Selector {
    /// A selector such as `.flash` or `#comments > li`.
    pub fn new(css: impl Into<String>) -> Self {
        Self(css.into())
    }

    /// The selector as written.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<Selector> for Target {
    fn from(selector: Selector) -> Self {
        Self(Kind::Selector(selector.0))
    }
}

macro_rules! id_from {
    ($($type:ty),*) => {$(
        impl From<$type> for Target {
            fn from(id: $type) -> Self {
                Self(Kind::Id(id.into()))
            }
        }
    )*};
}

id_from!(String, &str, &String, &mut str, Box<str>, Cow<'_, str>, char);
