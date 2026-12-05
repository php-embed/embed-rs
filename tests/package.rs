//! The `laravel` feature inside a Laravel Rust application: the provider, the configuration
//! section, the `embed_kit::get` facade, the `embed:get` command, and `client::fake()`.

#[path = "common/server.rs"]
mod server;

use std::time::Duration;

use embed_kit::{Crawler, Embed, EmbedConfig, Extractor, UrlPolicy};
use laravel::foundation::ApplicationBuilder;
use laravel::http::client::{self, FakeResponse};
use laravel::testing::prelude::*;
use server::LocalServer;

fn configure() -> ApplicationBuilder {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(embed_kit::EmbedServiceProvider);
        })
}

fn create() -> Application {
    configure().create()
}

/// An HTML response of Laravel's fake.
fn html(body: impl Into<String>) -> FakeResponse {
    client::response().header("content-type", "text/html").body(body.into())
}

/// A page with this markup in its `<head>`.
fn page(head: &str) -> String {
    format!("<!DOCTYPE html><html><head><title>Page title</title>{head}</head><body></body></html>")
}

const ARTICLE: &str = r#"<meta property="og:title" content="Hola desde Embed"><meta property="og:description" content="Una página de prueba">"#;

fn tuned() -> Application {
    configure()
        .with_env("EMBED_USER_AGENT", "LaravelEmbed/1.0")
        .with_env("EMBED_TIMEOUT", "3")
        .with_env("EMBED_MAX_REDIRECTS", "4")
        .with_env("EMBED_ALLOWED_HOSTS", "wiki.corp,*.lan")
        .with_env("EMBED_ALLOWED_PORTS", "80,443")
        .with_env("EMBED_TWITCH_PARENT", "example.com")
        .with_env("EMBED_MASTODON_IFRAME", "true")
        .create()
}

#[laravel::test(app = create)]
async fn the_configuration_has_the_php_defaults(app: Application) {
    let config = app.config().section::<EmbedConfig>();

    assert!(config.user_agent.contains("Firefox/73.0"));
    assert_eq!(config.timeout, Duration::from_secs(10));
    assert_eq!(config.max_redirects, 10);
    assert!(config.follow_redirects);
    assert!(config.verify_ssl);
    assert!(!config.allow_private_networks);
    assert!(config.settings().all().is_empty());
}

#[laravel::test(app = tuned)]
async fn the_configuration_reads_the_environment(app: Application) {
    let config = app.config().section::<EmbedConfig>();

    assert_eq!(config.user_agent, "LaravelEmbed/1.0");
    assert_eq!(config.timeout, Duration::from_secs(3));
    assert_eq!(config.max_redirects, 4);
    assert_eq!(config.allowed_hosts, ["wiki.corp", "*.lan"]);
    assert_eq!(config.settings().str("twitch:parent"), Some("example.com"));
    assert!(config.settings().is_true("mastodon:iframe"));

    let policy = config.url_policy();
    let blocked = policy
        .validate(&url::Url::parse("http://8.8.8.8:8080/").unwrap())
        .await
        .unwrap_err();
    assert!(blocked.is_blocked());
    assert!(
        policy
            .validate(&url::Url::parse("http://10.0.0.7/").unwrap())
            .await
            .is_err()
    );
}

#[laravel::test(app = create)]
async fn the_provider_registers_the_service(app: Application) {
    let _ = &app;
    let _http = client::fake().with("*", html(page(ARTICLE)));

    let embed = laravel::resolve::<Embed>().await.unwrap();
    let info = embed.get("http://8.8.8.8/article").await.unwrap();

    assert_eq!(info.title(), Some("Hola desde Embed"));
}

#[laravel::test(app = create)]
async fn the_facade_reads_a_page_like_client_get(app: Application) {
    let _ = &app;
    let http = client::fake().with("*", html(page(ARTICLE)));

    let info = embed_kit::get("http://8.8.8.8/article").await.unwrap();

    assert_eq!(info.title(), Some("Hola desde Embed"));
    assert_eq!(info.description(), Some("Una página de prueba"));
    http.assert_sent(|request| {
        request.url() == "http://8.8.8.8/article"
            && request
                .header("user-agent")
                .is_some_and(|agent| agent.contains("Firefox/73.0"))
    });

    let infos = embed_kit::get_multi(["http://8.8.8.8/a", "http://8.8.8.8/b"])
        .await
        .unwrap();
    assert_eq!(
        infos
            .iter()
            .map(|info| info.url().path().to_owned())
            .collect::<Vec<_>>(),
        ["/a", "/b"]
    );
}

#[laravel::test(app = tuned)]
async fn the_facade_uses_the_configured_user_agent(app: Application) {
    let _ = &app;
    let http = client::fake().with("*", html(page(ARTICLE)));

    embed_kit::get("http://8.8.8.8/article").await.unwrap();

    http.assert_sent(|request| request.has_header("user-agent", "LaravelEmbed/1.0"));
}

#[laravel::test(app = create)]
async fn the_facade_refuses_private_addresses(app: Application) {
    let _ = &app;
    let http = client::fake();

    let error = embed_kit::get("http://127.0.0.1/secret").await.unwrap_err();

    assert_eq!(error.status().as_u16(), 422);
    assert!(
        error
            .downcast_ref::<embed_kit::EmbedError>()
            .is_some_and(embed_kit::EmbedError::is_blocked),
        "{error}"
    );
    assert_eq!(error.to_string(), "The URL resolves to a non-public address.");
    http.assert_nothing_sent();
}

#[laravel::test(app = create)]
async fn the_command_shows_a_page(app: Application) {
    let _http = client::fake().with("*", html(page(ARTICLE)));

    app.command("embed:get http://8.8.8.8/article")
        .await
        .assert_successful()
        .assert_output_contains("Hola desde Embed")
        .assert_output_contains("Una página de prueba");

    app.command("embed:get http://8.8.8.8/article --json")
        .await
        .assert_successful()
        .assert_output_contains(r#""title": "Hola desde Embed""#);
}

#[laravel::test]
async fn the_futures_can_move_between_threads() {
    fn send<T: Send>(_: &T) {}

    let embed = Embed::default();
    send(&embed.get("https://example.com/"));
    send(&embed.get_multi(["https://example.com/"]));
    send(&embed_kit::get("https://example.com/"));

    fn shared<T: Send + Sync>() {}
    fn movable<T: Send>() {}
    shared::<Embed>();
    // The parsed HTML caches some values inside, so an `Extractor` moves between threads
    // (it can cross an `.await`) but isn't shared by reference between them.
    movable::<Extractor>();
}

struct Intranet;

impl embed_kit::Adapter for Intranet {
    fn provider_name(&self, _extractor: &Extractor) -> String {
        "Intranet".to_owned()
    }
}

/// An application that replaces the package's service, as `src/app.rs` would.
fn customized() -> Application {
    configure()
        .with_services(|app| {
            app.singleton(async |app| {
                let config = app.config().section::<EmbedConfig>();

                Ok(Embed::with_config(config)
                    .adapter("8.8.8.8", Intranet)
                    .setting("twitch:parent", "example.com"))
            });
        })
        .create()
}

#[laravel::test(app = customized)]
async fn an_application_may_replace_the_service(app: Application) {
    let _ = &app;
    let _http = client::fake().with("*", html(page(ARTICLE)));

    let info = embed_kit::get("http://8.8.8.8/article").await.unwrap();

    assert_eq!(info.provider_name(), "Intranet");
    assert_eq!(info.setting("twitch:parent"), Some(&serde_json::json!("example.com")));
}

#[laravel::test(app = create)]
async fn laravel_client_follows_pinned_redirects_to_a_real_server(app: Application) {
    let _ = &app;
    let server = LocalServer::start().await;
    let crawler = Crawler::new(
        EmbedConfig {
            timeout: Duration::from_secs(3),
            connect_timeout: Duration::from_secs(3),
            ..EmbedConfig::default()
        },
        UrlPolicy::default()
            .with_allowed_hosts(["allowed.test"])
            .with_resolver(|_| vec!["127.0.0.1".to_owned()]),
    );

    assert!(embed_kit::http::LaravelTransport::available());

    let url = url::Url::parse(&server.url("/chain?i=0&n=2")).unwrap();
    let response = crawler.get(&url).await.unwrap();

    assert_eq!(response.text(), "done");
    assert_eq!(server.queries(), ["i=0&n=2", "i=1&n=2", "i=2&n=2"]);
}

#[laravel::test(app = create)]
async fn a_transport_of_its_own_wins_over_laravel_client(app: Application) {
    let _ = &app;
    let laravel = client::fake();
    let own = embed_kit::Fake::new().with(
        "*",
        embed_kit::response()
            .header("content-type", "text/html")
            .body(page(ARTICLE)),
    );

    let info = Embed::new()
        .url_policy(UrlPolicy::default().with_resolver(|_| vec!["8.8.8.8".to_owned()]))
        .transport(own.clone())
        .get("http://8.8.8.8/article")
        .await
        .unwrap();

    assert_eq!(info.title(), Some("Hola desde Embed"));
    own.assert_sent_count(1);
    laravel.assert_nothing_sent();
}
