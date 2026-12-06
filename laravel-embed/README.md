# laravel-embed

[Laravel Rust](https://laravel.com/rust/docs) package for [embed-kit](https://crates.io/crates/embed-kit): get the information of any web page (title, description, image, embed code, oEmbed, Open Graph, Twitter Cards, JSON-LD, and HTML). A port of [php-embed/Embed](https://github.com/php-embed/Embed) 4.8.0.

This crate depends on `embed-kit` with the `laravel` feature and re-exports that API. Add it with `cargo add laravel-embed` and register the provider.

If you are not using Laravel Rust, depend on [embed-kit](https://crates.io/crates/embed-kit) instead.

## Installation

From your application's directory:

```shell
cargo add laravel-embed
```

That adds this to your `Cargo.toml`:

```toml
[dependencies]
laravel-embed = "0.1"
```

To try a local copy of this repository:

```toml
laravel-embed = { path = "../embed-rs/laravel-embed" }
```

Register the provider in `src/app.rs`:

```rust,ignore
use laravel::Application;

Application::configure()
    .with_providers(|providers| {
        providers.add(laravel_embed::EmbedServiceProvider);
    })
```

You do not need to enable any `laravel-rust` features for this package. Cargo unifies features with those of your application.

The provider adds:

| What | Where |
| --- | --- |
| The `EmbedConfig` section, read from `EMBED_*` variables | `app.config().section::<EmbedConfig>()` or `Section<EmbedConfig>` |
| The `Embed` service as a singleton | `Inject<Embed>` in handlers, `laravel::resolve::<Embed>()` anywhere |
| The facade | `laravel_embed::get(url)` and `laravel_embed::get_multi(urls)` |
| The command | `laravel embed:get <url> [--json]` |

## The facade

Same as `client::get`, from a handler, a command, or a task:

```rust,ignore
let info = laravel_embed::get("https://www.youtube.com/watch?v=eiHXASgRTcA").await?;
let infos = laravel_embed::get_multi(["https://vimeo.com/235352744", "https://github.com/oscarotero"]).await?;
```

## In a handler

```rust,ignore
use laravel::prelude::*;

pub async fn preview(embed: Inject<laravel_embed::Embed>) -> laravel::Result<Json<serde_json::Value>> {
    let info = embed.get("https://vimeo.com/235352744").await?;

    Ok(Json(info.to_json()))
}
```

## From the console

```shell
laravel embed:get https://vimeo.com/235352744
laravel embed:get https://vimeo.com/235352744 --json
```

## Tests

Inside an application, requests go through Laravel Rust's HTTP client, so `client::fake()` answers them like any other request:

```rust,ignore
#[laravel::test]
async fn shows_the_preview(app: Application) {
    let http = client::fake().with("*", client::response().header("content-type", "text/html").body("<title>Hello</title>"));

    let info = laravel_embed::get("https://example.com/").await.unwrap();

    assert_eq!(info.title(), Some("Hello"));
    http.assert_sent_count(1);
}
```

A transport set with `Embed::transport(...)` always wins.

## Configuration

Every variable is optional. The names and defaults are the same as in `embed-kit`.

| Variable | Default |
| --- | --- |
| `EMBED_USER_AGENT` | Firefox 73 on macOS |
| `EMBED_TIMEOUT` | 10 seconds |
| `EMBED_CONNECT_TIMEOUT` | 10 seconds |
| `EMBED_MAX_REDIRECTS` | 10 (negative is 50) |
| `EMBED_FOLLOW_REDIRECTS` | `true` |
| `EMBED_VERIFY_SSL` | `true` |
| `EMBED_ALLOW_PRIVATE_NETWORKS` | `false` |
| `EMBED_ALLOWED_HOSTS` | none, comma separated |
| `EMBED_ALLOWED_PORTS` | any, comma separated |
| `EMBED_FACEBOOK_TOKEN` | none |
| `EMBED_INSTAGRAM_TOKEN` | none |
| `EMBED_TWITTER_TOKEN` | none |
| `EMBED_TWITCH_PARENT` | none |
| `EMBED_MASTODON_IFRAME` | `false` |

You can also change the section in `src/app.rs` with `config.section_mut::<EmbedConfig>()`.

## Authors

- [Oscar Otero](https://oscarotero.com)
- [Vítor de Oliveira](mailto:vitorjaime@gmail.com)

## License

MIT. See [LICENSE](LICENSE).
