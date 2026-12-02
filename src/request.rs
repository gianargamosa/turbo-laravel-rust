use laravel::context;
use laravel::http::Request;

use crate::STREAM_FORMAT;

pub(crate) const REQUEST_ID: &str = "turbo_request_id";

/// Whether the client accepts Turbo Stream responses.
///
/// Turbo adds the stream format to `Accept` on every non-`GET` form submission, so this is how
/// a handler knows it may answer with [`TurboStream`](crate::TurboStream)s instead of a redirect.
pub fn wants_stream(request: &Request) -> bool {
    request
        .header("accept")
        .is_some_and(|accept| accept.contains(STREAM_FORMAT))
}

/// The id of the `<turbo-frame>` that made this request, if any.
pub fn frame(request: &Request) -> Option<&str> {
    request.header("turbo-frame")
}

/// Whether a form inside a `<turbo-frame>` was submitted.
///
/// A form inside a frame can't follow a redirect to a page that lacks that frame, so answer it
/// with streams. Forms outside frames can keep redirecting as usual.
pub fn submitted_from_frame(request: &Request) -> bool {
    wants_stream(request) && frame(request).is_some()
}

pub(crate) fn track_request_id(request: &Request) {
    if let Some(id) = request.header("x-turbo-request-id") {
        context::add_hidden(REQUEST_ID, id.to_owned());
    }
}
