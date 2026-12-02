use ::laravel::config::{Config, Env};
use ::laravel::container::Registrar;
use ::laravel::foundation::ServiceProvider;

use crate::client::MutlucellClient;
use crate::integration::config::MutlucellConfig;

/// Registers the `mutlucell` config section, the [`MutlucellClient`] singleton and `mutlucell:test`.
///
/// ```ignore
/// Application::configure().with_providers(|providers| {
///     providers.add(laravel_mutlucell::MutlucellServiceProvider);
/// })
/// ```
///
/// Resolve the client anywhere with `laravel::resolve::<MutlucellClient>().await?` or
/// `Inject<MutlucellClient>`.
#[derive(Debug, Clone, Copy, Default)]
pub struct MutlucellServiceProvider;

impl ServiceProvider for MutlucellServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        config.discover(env!("CARGO_CRATE_NAME"), env);
    }

    fn register(&self, app: &mut Registrar) {
        app.singleton(async |app| {
            let settings = app.config().section::<MutlucellConfig>();

            Ok(MutlucellClient::new(settings.client_config())?)
        });

        app.discover(env!("CARGO_CRATE_NAME"));
    }
}
