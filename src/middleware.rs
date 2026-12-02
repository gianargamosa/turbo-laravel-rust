use laravel::http::{Next, Request, Response, StatusCode, middleware};

use crate::request::{frame, track_request_id, wants_stream};

/// Adapts every `web` request for Turbo. [`TurboServiceProvider`](crate::TurboServiceProvider)
/// registers it for you.
///
/// - Turns `302` redirects after Turbo form submissions into `303`, so `fetch` follows them with
///   `GET` even after `PUT`, `PATCH`, and `DELETE` requests.
/// - Shares `turbo_frame` with views: the requesting frame's id, or `none`.
/// - Remembers Turbo's `X-Turbo-Request-Id` so [`TurboStream::refresh`](crate::TurboStream::refresh)
///   broadcasts skip the tab that caused them.
#[middleware]
pub async fn handle_turbo_requests(request: Request, next: Next) -> Response {
    laravel::view::share("turbo_frame", frame(&request));
    track_request_id(&request);

    let wants_stream = wants_stream(&request);
    let response = next.run(request).await;

    if wants_stream && response.status() == StatusCode::FOUND {
        return response.with_status(StatusCode::SEE_OTHER);
    }

    response
}
