//! Helpers for testing Turbo endpoints.

use laravel::testing::TestRequest;

use crate::STREAM_FORMAT;

/// Sends a test request the way Turbo does.
///
/// ```ignore
/// use turbo::testing::TurboRequests;
///
/// app.post("/posts").turbo().in_turbo_frame("new_post").form([...]).await;
/// ```
pub trait TurboRequests: Sized {
    /// Accept Turbo Streams, as Turbo does on form submissions.
    fn turbo(self) -> Self;

    /// Send the request from the `<turbo-frame>` with the given id.
    fn in_turbo_frame(self, frame: impl AsRef<str>) -> Self;
}

impl TurboRequests for TestRequest {
    fn turbo(self) -> Self {
        self.header("accept", format!("{STREAM_FORMAT}, text/html, application/xhtml+xml"))
    }

    fn in_turbo_frame(self, frame: impl AsRef<str>) -> Self {
        self.header("turbo-frame", frame)
    }
}
