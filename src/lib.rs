//! [Hotwire Turbo](https://turbo.hotwired.dev) for [Laravel for Rust](https://laravel.com/rust).
//!
//! Register [`TurboServiceProvider`] in `src/app.rs`, then build in-place updates with
//! [`TurboStream`], wrap page regions in frames with the `turbo::macros` Jinja macros, and push
//! live updates to other browsers over Reverb with [`TurboStream::broadcast_to_others`].
//!
//! ```ignore
//! use turbo::TurboStream;
//!
//! pub async fn store(request: Request) -> laravel::Result<Response> {
//!     let message = create!(Message { ..form }).await?;
//!
//!     if turbo::wants_stream(&request) {
//!         return Ok(TurboStream::append("messages")
//!             .view("messages._message", data! { message })
//!             .into_response());
//!     }
//!
//!     Ok(redirect!(index).into_response())
//! }
//! ```
//!
//! See the README for the full guide.

mod dom_id;
mod middleware;
mod provider;
mod request;
mod stream;
mod target;
pub mod testing;

pub use dom_id::{dom_id, template_dom_id};
pub use middleware::handle_turbo_requests;
pub use provider::TurboServiceProvider;
pub use request::{frame, submitted_from_frame, wants_stream};
pub use stream::{TurboStream, TurboStreams, streams};
pub use target::{Selector, Target};

/// The MIME type of Turbo Stream responses.
pub const STREAM_FORMAT: &str = "text/vnd.turbo-stream.html";

/// The broadcast event name the `turbo-laravel-rust` JavaScript element listens for.
pub const BROADCAST_EVENT: &str = "turbo-stream";
