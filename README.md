# Embed in Rust

`embed-kit` gets the information of any web page (title, description, image, embed code, author, publication date, languages, feeds...) from its oEmbed, Open Graph, Twitter Cards, JSON-LD and HTML.

It is the Rust port of [php-embed/Embed](https://github.com/php-embed/Embed) 4.8.0, by Óscar Otero and Vítor de Oliveira. It works on its own, in any Rust program with Tokio, and also as a [Laravel Rust package](https://laravel.com/rust/docs/packages) with the `laravel` feature.

- Cargo package: [`embed-kit`](https://crates.io/crates/embed-kit). Imported as `embed_kit::...`.
- Code: [php-embed/embed-rs](https://github.com/php-embed/embed-rs). Documentation: [docs.rs/embed-kit](https://docs.rs/embed-kit).
- Rust 1.99 or newer (2024 edition). It needs a Tokio runtime.
- With no features, it does not depend on Laravel Rust: requests go out through its own client, over `reqwest` and rustls.
- With the `laravel` feature (Laravel Rust 0.2), it ships its configuration section, its service in the container, the `embed_kit::get` facade, the `embed:get` command, and requests go out through Laravel Rust's HTTP client, so `client::fake()` intercepts them in your tests.

## Standalone use in Rust, without Laravel

```shell
cargo add embed-kit
cargo add tokio --features macros,rt-multi-thread
```

```rust,no_run
use std::time::Duration;

use embed_kit::Embed;

#[tokio::main]
async fn main() -> Result<(), embed_kit::EmbedError> {
    let embed = Embed::new().timeout(Duration::from_secs(15));

    let info = embed.get("https://www.youtube.com/watch?v=eiHXASgRTcA").await?;

    info.title();          // Option<&str>
    info.description();    // Option<&str>
    info.url();            // &Url, the canonical URL
    info.image();          // Option<&Url>
    info.code();           // Option<&EmbedCode>, with html, width, height and ratio
    info.author_name();    // Option<&str>
    info.provider_name();  // &str
    info.published_time(); // Option<&jiff::ZonedDateTime>

    Ok(())
}
```

Several pages at once, in the same order:

```rust,no_run
# async fn example() -> Result<(), embed_kit::EmbedError> {
let infos = embed_kit::Embed::new()
    .get_multi(["https://vimeo.com/235352744", "https://github.com/oscarotero"])
    .await?;
# Ok(()) }
```

There is a complete example in `examples/standalone.rs`:

```shell
cargo run --example standalone -- https://vimeo.com/235352744
```

`Extractor` implements `Serialize`, so you can turn it into JSON with `serde_json::to_string(&info)` or `info.to_json()`. Keys are in snake_case (`author_name`, `published_time`...).

### Settings

`Embed::new()` uses the same defaults as PHP. They are changed with chainable methods:

```rust
use std::time::Duration;

use embed_kit::{Embed, UrlPolicy};

let embed = Embed::new()
    .timeout(Duration::from_secs(5))       // total budget, redirects included
    .connect_timeout(Duration::from_secs(3))
    .user_agent("MiApp/1.0")
    .max_redirects(5)                      // negative is 50
    .follow_redirects(true)
    .verify_ssl(true)
    .url_policy(UrlPolicy::default().with_allowed_hosts(["*.intranet.example"]))
    .header("Referer", "https://mi-sitio.example/")
    .setting("twitch:parent", "mi-sitio.example")
    .setting("facebook:token", "app|token");
```

Or with a complete `EmbedConfig`, which also carries the policy and the tokens:

```rust
use std::time::Duration;

use embed_kit::{Embed, EmbedConfig};

let config = EmbedConfig {
    timeout: Duration::from_secs(5),
    allowed_hosts: vec!["*.intranet.example".to_owned()],
    twitch_parent: Some("mi-sitio.example".to_owned()),
    ..EmbedConfig::default()
};

let embed = Embed::with_config(&config);
```

### Tests without the network

`embed_kit::Fake` answers requests without going to the network and records the ones it received, like `client::fake()` in Laravel Rust. Patterns accept `*` and are tried in order:

```rust,no_run
use embed_kit::http::{Fake, Request, response};
use embed_kit::{Embed, UrlPolicy};

# async fn example() -> Result<(), embed_kit::EmbedError> {
let http = Fake::new()
    .with("*/oembed*", 404)
    .with("*", |request: &Request| {
        response()
            .header("content-type", "text/html")
            .body(format!("<title>{}</title>", request.uri().path()))
    });

let info = Embed::new()
    .url_policy(UrlPolicy::default().with_resolver(|_| vec!["93.184.215.14".to_owned()]))
    .transport(http.clone())
    .get("https://example.com/hola")
    .await?;

assert_eq!(info.title(), Some("/hola"));
http.assert_sent(|request| request.url() == "https://example.com/hola");
# Ok(()) }
```

To send requests in another way, implement the `embed_kit::Transport` trait (like the PSR-18 client that PHP's `Crawler` accepted) and pass it with `Embed::transport(...)`. It receives a single request, with the addresses already checked by the policy; redirects are followed by the `Crawler`.

### Data from each source

Besides the already resolved properties, you can read each source directly:

```rust,no_run
use embed_kit::Source;

# async fn example() -> Result<(), embed_kit::EmbedError> {
let info = embed_kit::Embed::new().get("https://www.youtube.com/watch?v=eiHXASgRTcA").await?;

info.metas().str("og:title");                  // Open Graph, Twitter Cards and metas
info.oembed().str("author_name");              // oEmbed
info.oembed().int("width");
info.linked_data().str("author.name");         // JSON-LD, with dot-separated paths
info.document().select("article p").str(None); // the HTML, with CSS selectors
info.api().str("title");                       // the site's own API, if it has an adapter
info.get("providerName");                      // any property by name, as JSON
# Ok(()) }
```

## Use in Laravel Rust

From your application's directory, add the package with the `laravel` feature:

```shell
cargo add embed-kit --features laravel
```

That leaves this in your `Cargo.toml`:

```toml
[dependencies]
embed-kit = { version = "0.1", features = ["laravel"] }
```

To try a local copy of the repository, use `embed-kit = { path = "../embed-rs", features = ["laravel"] }`.

Then register the provider in `src/app.rs`:

```rust,ignore
use laravel::Application;

Application::configure()
    .with_providers(|providers| {
        providers.add(embed_kit::EmbedServiceProvider);
    })
```

The provider adds:

| What | Where |
| --- | --- |
| The `EmbedConfig` configuration section, read from `EMBED_*` variables | `app.config().section::<EmbedConfig>()` or `Section<EmbedConfig>` |
| The `Embed` service as a singleton | `Inject<Embed>` in handlers, `laravel::resolve::<Embed>()` anywhere |
| The facade | `embed_kit::get(url)` and `embed_kit::get_multi(urls)` |
| The command | `laravel embed:get <url> [--json]` |

You do not need to enable any `laravel-rust` features: Cargo unifies the package's features with those of your application.

### The facade

Same as `client::get`, from a handler, a command, or a task:

```rust,ignore
let info = embed_kit::get("https://www.youtube.com/watch?v=eiHXASgRTcA").await?;
let infos = embed_kit::get_multi(["https://vimeo.com/235352744", "https://github.com/oscarotero"]).await?;
```

### In a handler

```rust,ignore
use laravel::prelude::*;

pub async fn preview(embed: Inject<embed_kit::Embed>) -> laravel::Result<Json<serde_json::Value>> {
    let info = embed.get("https://vimeo.com/235352744").await?;

    Ok(Json(info.to_json()))
}
```

### From the console

```shell
laravel embed:get https://vimeo.com/235352744
laravel embed:get https://vimeo.com/235352744 --json
```

### Tests

Inside the application, requests go out through Laravel Rust's HTTP client, so `client::fake()` answers them like any other request:

```rust,ignore
#[laravel::test]
async fn shows_the_preview(app: Application) {
    let http = client::fake().with("*", client::response().header("content-type", "text/html").body("<title>Hola</title>"));

    let info = embed_kit::get("https://example.com/").await.unwrap();

    assert_eq!(info.title(), Some("Hola"));
    http.assert_sent_count(1);
}
```

Outside an application (with no Laravel Rust context), the same package uses its own client. A transport set with `Embed::transport(...)` always wins.

### Configuration

Every variable is optional.

| Variable | Default | PHP equivalent |
| --- | --- | --- |
| `EMBED_USER_AGENT` | Firefox 73 on macOS | `user_agent` |
| `EMBED_TIMEOUT` | 10 seconds | `timeout` (total budget, redirects included) |
| `EMBED_CONNECT_TIMEOUT` | 10 seconds | `connect_timeout` |
| `EMBED_MAX_REDIRECTS` | 10 (negative is 50) | `max_redirs` |
| `EMBED_FOLLOW_REDIRECTS` | `true` | `follow_location` |
| `EMBED_VERIFY_SSL` | `true` | `ssl_verify_host` and `ssl_verify_peer` |
| `EMBED_ALLOW_PRIVATE_NETWORKS` | `false` | `UrlPolicy::allowPrivateNetworks()` |
| `EMBED_ALLOWED_HOSTS` | none, comma separated | `UrlPolicy::withAllowedHosts()` |
| `EMBED_ALLOWED_PORTS` | any, comma separated | `UrlPolicy::withAllowedPorts()` |
| `EMBED_FACEBOOK_TOKEN` | none | `facebook:token` |
| `EMBED_INSTAGRAM_TOKEN` | none | `instagram:token` |
| `EMBED_TWITTER_TOKEN` | none | `twitter:token` |
| `EMBED_TWITCH_PARENT` | none | `twitch:parent` |
| `EMBED_MASTODON_IFRAME` | `false` | `mastodon:iframe` |

You can also change the section in `src/app.rs` with `config.section_mut::<EmbedConfig>()`. Without the feature, `EmbedConfig` is a plain struct and does not read the environment.

### Replacing the service

To add an adapter, a detector, or settings that do not come from the environment, register your own `Embed`. Your application's services are registered after the package's, so yours replaces it, and the facade uses it:

```rust,ignore
use embed_kit::{Embed, EmbedConfig};

Application::configure()
    .with_providers(|providers| {
        providers.add(embed_kit::EmbedServiceProvider);
    })
    .with_services(|app| {
        app.singleton(async |app| {
            let config = app.config().section::<EmbedConfig>();

            Ok(Embed::with_config(config)
                .adapter("intranet.example", Intranet)
                .setting("twitch:parent", "mi-sitio.example")
                .header("Referer", "https://mi-sitio.example/"))
        });
    })
```

## Custom adapters and detectors

An adapter implements only what changes; the rest uses the generic detection:

```rust
use embed_kit::{Adapter, Extractor, detectors};

struct Intranet;

impl Adapter for Intranet {
    fn provider_name(&self, _extractor: &Extractor) -> String {
        "Intranet".to_owned()
    }

    fn title(&self, extractor: &Extractor) -> Option<String> {
        detectors::title(extractor).map(|title| title.replace(" | Intranet", ""))
    }
}
```

And a custom detector returns a JSON value:

```rust
use serde_json::json;

let embed = embed_kit::Embed::new().detector("comments", |info| {
    json!(info.document().select("#comments .comment").nodes().len())
});
```

## Security (SSRF)

As in Embed 4.8, by default only `http` and `https` URLs whose host resolves to public addresses are requested. The policy (`UrlPolicy`) is applied before every request and every redirect, and the connection is pinned to the checked addresses, so a second DNS answer cannot move it to the internal network. It also blocks credentials in the URL, ports that are not allowed, unusual spellings of `127.0.0.1` (`2130706433`, `0x7f.1`, `[::ffff:7f00:1]`...) and strips `Authorization` and `Cookie` when a redirect changes host.

A block is `EmbedError::Blocked` and a network failure is `EmbedError::Network`. With the `laravel` feature, returned with `?` from a handler they respond 422 and 502.

The policy is the same with any transport: the core with `reqwest`, Laravel Rust's client, or one of your own, receive the already checked addresses and do not resolve the host again.

## Bundled adapters

The same 24 as in PHP, in the same order, for 26 hosts (and their subdomains): slides.com, pinterest.com, flickr.com, snipplr.com, play.cadenaser.com, ideone.com, gist.github.com, github.com, wikipedia.org, archive.org, facebook.com, instagram.com, imageshack.com, youtube.com, vimeo.com, twitch.tv, kick.com, bandcamp.com, twitter.com and x.com, bilibili.com, youku.com and tudou.com, music.163.com, v.qq.com and drive.google.com.

## PHP → Rust equivalents

| PHP | Rust |
| --- | --- |
| `$embed = new Embed();` | `Embed::new()`, `Embed::with_config(&config)`; in Laravel Rust, `Inject<Embed>` or `laravel::resolve::<Embed>()` |
| `$embed->get($url)` | `embed.get(url).await?`; in Laravel Rust, also `embed_kit::get(url).await?` |
| `$embed->getMulti($a, $b)` | `embed.get_multi([a, b]).await?` or `embed_kit::get_multi([a, b]).await?` |
| `$embed->setSettings([...])` | `Embed::setting(key, value)`, `Embed::settings(Settings)` or, in Laravel Rust, `EMBED_*` variables |
| `$info->title` | `info.title()` |
| `$info->authorName` | `info.author_name()` |
| `$info->publishedTime` (`DateTime`) | `info.published_time()` (`jiff::ZonedDateTime`, the same type as `laravel::time::ZonedDateTime`) |
| `$info->code->html` | `info.code().map(\|code\| &code.html)` |
| `(string) $info->url` | `info.url().as_str()` |
| `$info->getMetas()->str('og:title')` | `info.metas().str("og:title")` |
| `$info->getOEmbed()->int('width')` | `info.oembed().int("width")` |
| `$info->getLinkedData()->str('author', 'name')` | `info.linked_data().str("author.name")` |
| `$info->getDocument()->select('.//p')` | `info.document().select("p")` (CSS) |
| `$info->getApi()` | `info.api()` |
| `$info->getResponse()` | `info.response()` |
| `$extractor->addDetector('x', ...)` | `Embed::detector("x", \|info\| json!(...))` |
| `$factory->addAdapter('host', Clase::class)` | `Embed::adapter("host", MiAdaptador)` |
| `$crawler->addDefaultHeaders([...])` | `Embed::header(name, value)` |
| `$crawler->setUrlPolicy($policy)` | `Embed::url_policy(policy)` or `EMBED_ALLOWED_*` |
| `new Crawler($psr18Client)` | `Embed::transport(MiTransporte)` |
| `['timeout' => 5, 'follow_location' => false]` | `Embed::new().timeout(...).follow_redirects(false)` or `EmbedConfig { .. }` |
| `UrlPolicy::default()->withAllowedHosts('a', '*.b')` | `UrlPolicy::default().with_allowed_hosts(["a", "*.b"])` |
| `BlockedRequestException` | `EmbedError::Blocked { reason, .. }` (422) |
| `NetworkException` | `EmbedError::Network { .. }` (502) |
| `Embed\Http\FileClient` in tests | `embed_kit::Fake`, or Laravel Rust's `client::fake()` |

## Known differences

The port reproduces the snapshots of the PHP suite: of the 87 recorded pages, 84 give exactly the same result, field by field. The remaining differences come from the underlying libraries, not from Embed, and are listed in `tests/pages.rs`:

- **HTML is read with html5ever** (the browsers' HTML5 parser) instead of libxml (HTML4). On a Tumblr page with a second `<html lang="en">`, Rust reads the language and PHP does not; on a 457 KB Pinterest page, libxml misses the oEmbed `<link>` and the JSON-LD at the end of the `<body>`, and Rust finds them. libxml also cuts a `<script>` at the first `</` in a JavaScript string. To behave closer to libxml, the document is read without scripts: the content of `<noscript>` is HTML (so a `<meta http-equiv="refresh">` inside it is found), and `<title>` counts even if it ended up outside `<head>`.
- **Encodings are the WHATWG ones** (`encoding_rs`) and not `mbstring`'s: in Shift_JIS, `0x8160` is `～` (U+FF5E) and not `〜` (U+301C).
- **`Document::select` uses CSS selectors**, not XPath.
- **Cookies live only for the duration of a redirect chain**; there is no on-disk `cookies_path`.
- **Environment proxies are not used** (`http_proxy`), because the connection is pinned to the checked address.
- **`EMBED_VERIFY_SSL` is a single switch** instead of `ssl_verify_host` and `ssl_verify_peer`. There are no cURL error codes (6, 28, 47): errors are `EmbedError`.
- **If the oEmbed request or a site's API request fails**, the result is left empty and the error is reported with `tracing` (and with `laravel::report` inside a Laravel Rust application), as PHP did without throwing the exception.
- **A date taken from the path** (`/2024/05/01/...`) is midnight UTC; PHP set it to the time of the moment.
- **A URL with no path is written with a trailing `/`** (`https://example.com/`), as the `url` crate does.
- **A custom detector returns a `serde_json::Value`**. If it is called as a property (`title`, `image`...) and the value fits that type, it replaces it.
- **`Adapter::api` receives a `Page`** (URL, requested URL, status and settings) and not the extractor, because the parsed HTML cannot be shared across threads while it waits for the request. For the same reason, `Extractor` is `Send` but not `Sync`.
- **A `<meta refresh>` redirect to something that is not http** is ignored instead of failing, and a URL with `\` is read as a browser would read it (`http://a.com\@b` goes to `a.com`).
- **GET only**: Embed does not need other methods, so the cURL client's change from `POST` to `GET` on redirects was not ported.
- **Library name**: the package is `embed-kit` and is imported as `embed_kit`. If you prefer to write `embed::...`, rename it in your `Cargo.toml` with `embed = { package = "embed-kit", version = "0.1" }`. `laravel-rust` has an `laravel::embed` module and an `laravel::embed!` macro, to embed files in the binary, that have nothing to do with this package.
- **No `cookies_path` and no PSR-18 client**: the equivalent of passing another client to `Crawler` is to implement the `Transport` trait and give it with `Embed::transport(...)`.

## Tests

```shell
cargo test
cargo test --features laravel
```

The tests do not use the network: pages are served with `embed_kit::Fake` from the recordings of the PHP suite (`tests/fixtures/cache`) and compared with their results (`tests/fixtures/expected`). The HTTP client tests (redirects, cookies, `Referer`, timeout, DNS rebinding) use a local server on `127.0.0.1`. With `--features laravel`, the package tests in a Laravel Rust application are added (`tests/package.rs`): provider, configuration, facade, command, `client::fake()` and Laravel's client against the local server.

## Authors

- [Oscar Otero](https://oscarotero.com)
- [Vítor de Oliveira](mailto:vitorjaime@gmail.com)

## License

MIT, like the original. See [LICENSE](LICENSE).
