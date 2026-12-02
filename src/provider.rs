use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;

use crate::{handle_turbo_requests, template_dom_id};

/// Registers the `turbo::` views, the `dom_id` template function, and the
/// [`handle_turbo_requests`] middleware on the `web` group.
///
/// ```ignore
/// Application::configure()
///     .with_providers(|providers| {
///         providers.add(turbo::TurboServiceProvider);
///     })
/// ```
pub struct TurboServiceProvider;

impl ServiceProvider for TurboServiceProvider {
    fn register(&self, app: &mut Registrar) {
        app.views().namespace("turbo", laravel::embed!("resources/views"));

        app.views().minijinja(|environment| {
            environment.add_function("dom_id", template_dom_id);
        });

        app.middleware().web(|web| {
            web.append(handle_turbo_requests);
        });
    }
}
