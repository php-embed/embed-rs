//! The service provider that installs Embed in a Laravel Rust application.

use laravel::config::{Config, Env, Section};
use laravel::container::{Registrar, singleton};
use laravel::foundation::ServiceProvider;

use crate::{Embed, EmbedConfig};

/// Installs Embed: the `EmbedConfig` section, the `Embed` service, and the `embed:get` command.
///
/// ```no_run
/// // src/app.rs
/// use laravel::Application;
///
/// Application::configure()
///     .with_providers(|providers| {
///         providers.add(embed_kit::EmbedServiceProvider);
///     });
/// ```
pub struct EmbedServiceProvider;

impl ServiceProvider for EmbedServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        config.discover(env!("CARGO_CRATE_NAME"), env);
    }

    fn register(&self, app: &mut Registrar) {
        app.discover(env!("CARGO_CRATE_NAME"));
    }
}

/// The `Embed` service, configured from the `embed` section.
#[singleton]
async fn embed(config: Section<EmbedConfig>) -> laravel::Result<Embed> {
    Ok(Embed::with_config(&config))
}
