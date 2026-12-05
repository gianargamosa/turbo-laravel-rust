use std::collections::BTreeMap;

use laravel::broadcast::{PendingChannel, PendingSend};
use laravel::context;
use laravel::http::{IntoResponse, Response};
use laravel::view::{Attributes, Html, IntoViewData, View, view};
use serde_json::{Value, json};

use crate::request::REQUEST_ID;
use crate::target::{Kind, Selector, Target};
use crate::{BROADCAST_EVENT, STREAM_FORMAT};

/// A single `<turbo-stream>` action.
///
/// Return it from a handler to answer with the Turbo Stream content type, combine several with
/// [`streams`], or send it to other browsers with [`broadcast_to`](Self::broadcast_to).
///
/// ```ignore
/// TurboStream::append("comments").view("comments._comment", data! { comment })
/// TurboStream::replace(turbo::dom_id("post", post.id)).view("posts._post", data! { post }).morph()
/// TurboStream::remove("notice")
/// TurboStream::update(Selector::new(".flash")).html(Html::raw("<p>Saved</p>"))
/// ```
#[must_use]
#[derive(Debug, Clone)]
pub struct TurboStream {
    action: String,
    target: Option<Target>,
    content: Content,
    attributes: BTreeMap<String, String>,
}

#[derive(Debug, Clone)]
enum Content {
    None,
    View(Box<View>),
    Html(Html),
}

impl TurboStream {
    /// Any action on the target, including custom actions.
    pub fn action(action: impl Into<String>, target: impl Into<Target>) -> Self {
        Self {
            action: action.into(),
            target: Some(target.into()),
            content: Content::None,
            attributes: BTreeMap::new(),
        }
    }

    /// Append the content inside the target.
    pub fn append(target: impl Into<Target>) -> Self {
        Self::action("append", target)
    }

    /// Prepend the content inside the target.
    pub fn prepend(target: impl Into<Target>) -> Self {
        Self::action("prepend", target)
    }

    /// Insert the content before the target.
    pub fn before(target: impl Into<Target>) -> Self {
        Self::action("before", target)
    }

    /// Insert the content after the target.
    pub fn after(target: impl Into<Target>) -> Self {
        Self::action("after", target)
    }

    /// Replace the target's children with the content.
    pub fn update(target: impl Into<Target>) -> Self {
        Self::action("update", target)
    }

    /// Replace the target itself with the content.
    pub fn replace(target: impl Into<Target>) -> Self {
        Self::action("replace", target)
    }

    /// Remove the target.
    pub fn remove(target: impl Into<Target>) -> Self {
        Self::action("remove", target)
    }

    /// Ask the page to refresh itself, morphing when the page opts in with `refreshes_with`.
    ///
    /// Inside a request, the stream carries Turbo's request id so the tab that caused the change
    /// ignores its own refresh.
    pub fn refresh() -> Self {
        let stream = Self {
            action: "refresh".into(),
            target: None,
            content: Content::None,
            attributes: BTreeMap::new(),
        };

        match context::get_hidden::<String>(REQUEST_ID) {
            Some(id) => stream.attribute("request-id", id),
            None => stream,
        }
    }

    /// Target every element matching a CSS selector instead of a single id.
    #[deprecated(since = "0.1.2", note = "pass `Selector::new(..)` as the target instead")]
    pub fn targets(mut self, selector: impl Into<String>) -> Self {
        self.target = Some(Selector::new(selector).into());
        self
    }

    /// Render a view as the stream's content.
    pub fn view(mut self, name: impl Into<String>, data: impl IntoViewData) -> Self {
        self.content = Content::View(Box::new(view(name, data)));
        self
    }

    /// Use markup as the stream's content. Escape untrusted input before wrapping it in `Html`.
    pub fn html(mut self, html: Html) -> Self {
        self.content = Content::Html(html);
        self
    }

    /// Morph instead of replacing, for `replace` and `update`.
    pub fn morph(self) -> Self {
        self.attribute("method", "morph")
    }

    /// Add an attribute to the `<turbo-stream>` element.
    pub fn attribute(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.attributes.insert(name.into(), value.into());
        self
    }

    /// Render the `<turbo-stream>` markup.
    ///
    /// The element is built here rather than in a view, since rendering a view costs far more than
    /// the element itself, and replies stream in as one stream per piece of text.
    pub fn render(&self) -> laravel::Result<Html> {
        let mut markup = format!("<turbo-stream {}>", self.element_attributes()?);

        if !matches!(self.action.as_str(), "remove" | "refresh") {
            markup.push_str("<template>");
            match &self.content {
                Content::None => {}
                Content::View(view) => markup.push_str(view.render()?.as_str()),
                Content::Html(html) => markup.push_str(html.as_str()),
            }
            markup.push_str("</template>");
        }
        markup.push_str("</turbo-stream>");

        Ok(Html::raw(markup))
    }

    /// `action` and the target first, then the added attributes, which replace them when they
    /// share a name.
    fn element_attributes(&self) -> laravel::Result<Attributes> {
        let mut element = Attributes::new();
        element.insert("action", self.action.as_str())?;
        match &self.target {
            None => {}
            Some(Target(Kind::Id(id))) => element.insert("target", id.as_str())?,
            Some(Target(Kind::Selector(selector))) => element.insert("targets", selector.as_str())?,
        }

        let mut added = Attributes::new();
        for (name, value) in &self.attributes {
            added.insert(name, value.as_str())?;
        }

        Ok(added.merge(element))
    }

    /// Queue a broadcast of this stream to a channel. Await the result, optionally chaining
    /// `to_others()` or any other broadcast option first.
    ///
    /// Use [`broadcast_to_others`](Self::broadcast_to_others) from model listeners instead, so a
    /// broadcast failure can't fail a request whose write already succeeded.
    pub fn broadcast_to(self, channel: PendingChannel) -> laravel::Result<PendingSend<'static, Value>> {
        Ok(channel.send(BROADCAST_EVENT, self.payload()?))
    }

    /// Like [`broadcast_to`](Self::broadcast_to), but publishes immediately instead of queueing.
    pub fn broadcast_now_to(self, channel: PendingChannel) -> laravel::Result<PendingSend<'static, Value>> {
        Ok(channel.send_now(BROADCAST_EVENT, self.payload()?))
    }

    /// Queue a broadcast to every browser except the tab that sent the current request, and
    /// report (rather than return) any failure.
    pub async fn broadcast_to_others(self, channel: PendingChannel) {
        let delivered = match self.broadcast_to(channel) {
            Ok(send) => send.to_others().await,
            Err(error) => Err(error),
        };

        if let Err(error) = delivered {
            laravel::report(error);
        }
    }

    fn payload(&self) -> laravel::Result<Value> {
        Ok(json!({ "message": self.render()?.into_string() }))
    }
}

impl IntoResponse for TurboStream {
    fn into_response(self) -> Response {
        streams([self]).into_response()
    }
}

/// Several [`TurboStream`]s sent in one response.
///
/// Build one with [`streams`], or collect it from an iterator of streams.
#[must_use]
#[derive(Debug, Clone, Default)]
pub struct TurboStreams(Vec<TurboStream>);

/// Combine several streams into one response.
///
/// ```ignore
/// turbo::streams([
///     TurboStream::prepend("posts").view("posts._post", data! { post }),
///     TurboStream::update("new_post").html(Html::raw("")),
/// ])
/// ```
pub fn streams(streams: impl IntoIterator<Item = TurboStream>) -> TurboStreams {
    streams.into_iter().collect()
}

impl FromIterator<TurboStream> for TurboStreams {
    fn from_iter<I: IntoIterator<Item = TurboStream>>(streams: I) -> Self {
        Self(streams.into_iter().collect())
    }
}

impl Extend<TurboStream> for TurboStreams {
    fn extend<I: IntoIterator<Item = TurboStream>>(&mut self, streams: I) {
        self.0.extend(streams);
    }
}

impl TurboStreams {
    /// Render every stream's markup, in order.
    pub fn render(&self) -> laravel::Result<Html> {
        let mut markup = String::new();

        for stream in &self.0 {
            markup.push_str(stream.render()?.as_str());
        }

        Ok(Html::raw(markup))
    }
}

impl IntoResponse for TurboStreams {
    fn into_response(self) -> Response {
        match self.render() {
            Ok(html) => html.into_response().with_header("content-type", STREAM_FORMAT),
            Err(error) => error.into_response(),
        }
    }
}
