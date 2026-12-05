# Embed en Rust

`embed-kit` obtiene la información de cualquier página web (título, descripción, imagen, código para incrustar, autor, fecha de publicación, idiomas, feeds...) a partir de su oEmbed, Open Graph, Twitter Cards, JSON-LD y HTML.

Es el port a Rust de [php-embed/Embed](https://github.com/php-embed/Embed) 4.8.0, de Óscar Otero. Funciona solo, en cualquier programa de Rust con Tokio, y también como [paquete de Laravel Rust](https://laravel.com/rust/docs/packages) con la feature `laravel`.

- Paquete de Cargo: [`embed-kit`](https://crates.io/crates/embed-kit). Se importa como `embed_kit::...`.
- Código: [php-embed/embed-rs](https://github.com/php-embed/embed-rs). Documentación: [docs.rs/embed-kit](https://docs.rs/embed-kit).
- Rust 1.99 o más nuevo (edición 2024). Necesita un runtime de Tokio.
- Sin features, no depende de Laravel Rust: las peticiones salen por su propio cliente, sobre `reqwest` y rustls.
- Con la feature `laravel` (Laravel Rust 0.2), trae su sección de configuración, su servicio en el contenedor, la fachada `embed_kit::get`, el comando `embed:get`, y las peticiones salen por el cliente HTTP de Laravel Rust, así que `client::fake()` las intercepta en tus tests.

## Uso en Rust, sin Laravel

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
    info.url();            // &Url, la URL canónica
    info.image();          // Option<&Url>
    info.code();           // Option<&EmbedCode>, con html, width, height y ratio
    info.author_name();    // Option<&str>
    info.provider_name();  // &str
    info.published_time(); // Option<&jiff::ZonedDateTime>

    Ok(())
}
```

Varias páginas a la vez, en el mismo orden:

```rust,no_run
# async fn example() -> Result<(), embed_kit::EmbedError> {
let infos = embed_kit::Embed::new()
    .get_multi(["https://vimeo.com/235352744", "https://github.com/oscarotero"])
    .await?;
# Ok(()) }
```

Hay un ejemplo completo en `examples/standalone.rs`:

```shell
cargo run --example standalone -- https://vimeo.com/235352744
```

`Extractor` implementa `Serialize`, así que lo puedes pasar a JSON con `serde_json::to_string(&info)` o `info.to_json()`. Las claves van en snake_case (`author_name`, `published_time`...).

### Ajustes

`Embed::new()` usa los mismos valores por defecto que PHP. Se cambian con métodos que se encadenan:

```rust
use std::time::Duration;

use embed_kit::{Embed, UrlPolicy};

let embed = Embed::new()
    .timeout(Duration::from_secs(5))       // presupuesto total, redirecciones incluidas
    .connect_timeout(Duration::from_secs(3))
    .user_agent("MiApp/1.0")
    .max_redirects(5)                      // negativo es 50
    .follow_redirects(true)
    .verify_ssl(true)
    .url_policy(UrlPolicy::default().with_allowed_hosts(["*.intranet.example"]))
    .header("Referer", "https://mi-sitio.example/")
    .setting("twitch:parent", "mi-sitio.example")
    .setting("facebook:token", "app|token");
```

O con un `EmbedConfig` completo, que también trae la política y los tokens:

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

### Tests sin red

`embed_kit::Fake` responde las peticiones sin salir a la red y guarda las que recibió, como `client::fake()` en Laravel Rust. Los patrones aceptan `*` y se prueban en orden:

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

Para mandar las peticiones de otra manera, implementa el trait `embed_kit::Transport` (como el cliente PSR-18 que recibía el `Crawler` de PHP) y pásalo con `Embed::transport(...)`. Recibe una sola petición, con las direcciones ya comprobadas por la política; las redirecciones las sigue el `Crawler`.

### Los datos de cada fuente

Además de las propiedades ya resueltas, puedes leer cada fuente directamente:

```rust,no_run
use embed_kit::Source;

# async fn example() -> Result<(), embed_kit::EmbedError> {
let info = embed_kit::Embed::new().get("https://www.youtube.com/watch?v=eiHXASgRTcA").await?;

info.metas().str("og:title");                  // Open Graph, Twitter Cards y metas
info.oembed().str("author_name");              // oEmbed
info.oembed().int("width");
info.linked_data().str("author.name");         // JSON-LD, con rutas separadas por punto
info.document().select("article p").str(None); // el HTML, con selectores CSS
info.api().str("title");                       // la API propia del sitio, si tiene adaptador
info.get("providerName");                      // cualquier propiedad por nombre, como JSON
# Ok(()) }
```

## Uso en Laravel Rust

Desde la carpeta de tu aplicación, añade el paquete con la feature `laravel`:

```shell
cargo add embed-kit --features laravel
```

Queda así en tu `Cargo.toml`:

```toml
[dependencies]
embed-kit = { version = "0.1", features = ["laravel"] }
```

Para probar una copia local del repositorio, usa `embed-kit = { path = "../embed-rs", features = ["laravel"] }`.

Después registra el proveedor en `src/app.rs`:

```rust,ignore
use laravel::Application;

Application::configure()
    .with_providers(|providers| {
        providers.add(embed_kit::EmbedServiceProvider);
    })
```

El proveedor añade:

| Qué | Dónde |
| --- | --- |
| La sección de configuración `EmbedConfig`, leída de variables `EMBED_*` | `app.config().section::<EmbedConfig>()` o `Section<EmbedConfig>` |
| El servicio `Embed` como singleton | `Inject<Embed>` en handlers, `laravel::resolve::<Embed>()` en cualquier parte |
| La fachada | `embed_kit::get(url)` y `embed_kit::get_multi(urls)` |
| El comando | `laravel embed:get <url> [--json]` |

No hace falta activar ninguna feature de `laravel-rust`: Cargo une las del paquete con las de tu aplicación.

### La fachada

Igual que `client::get`, en un handler, un comando o una tarea:

```rust,ignore
let info = embed_kit::get("https://www.youtube.com/watch?v=eiHXASgRTcA").await?;
let infos = embed_kit::get_multi(["https://vimeo.com/235352744", "https://github.com/oscarotero"]).await?;
```

### En un handler

```rust,ignore
use laravel::prelude::*;

pub async fn preview(embed: Inject<embed_kit::Embed>) -> laravel::Result<Json<serde_json::Value>> {
    let info = embed.get("https://vimeo.com/235352744").await?;

    Ok(Json(info.to_json()))
}
```

### Desde la consola

```shell
laravel embed:get https://vimeo.com/235352744
laravel embed:get https://vimeo.com/235352744 --json
```

### Tests

Dentro de la aplicación, las peticiones salen por el cliente HTTP de Laravel Rust, así que `client::fake()` las responde como a cualquier otra:

```rust,ignore
#[laravel::test]
async fn shows_the_preview(app: Application) {
    let http = client::fake().with("*", client::response().header("content-type", "text/html").body("<title>Hola</title>"));

    let info = embed_kit::get("https://example.com/").await.unwrap();

    assert_eq!(info.title(), Some("Hola"));
    http.assert_sent_count(1);
}
```

Fuera de una aplicación (sin contexto de Laravel Rust), el mismo paquete usa su propio cliente. Un transporte puesto con `Embed::transport(...)` siempre gana.

### Configuración

Todas las variables son opcionales.

| Variable | Por defecto | Equivale en PHP a |
| --- | --- | --- |
| `EMBED_USER_AGENT` | Firefox 73 en macOS | `user_agent` |
| `EMBED_TIMEOUT` | 10 segundos | `timeout` (presupuesto total, redirecciones incluidas) |
| `EMBED_CONNECT_TIMEOUT` | 10 segundos | `connect_timeout` |
| `EMBED_MAX_REDIRECTS` | 10 (negativo es 50) | `max_redirs` |
| `EMBED_FOLLOW_REDIRECTS` | `true` | `follow_location` |
| `EMBED_VERIFY_SSL` | `true` | `ssl_verify_host` y `ssl_verify_peer` |
| `EMBED_ALLOW_PRIVATE_NETWORKS` | `false` | `UrlPolicy::allowPrivateNetworks()` |
| `EMBED_ALLOWED_HOSTS` | ninguno, separados por coma | `UrlPolicy::withAllowedHosts()` |
| `EMBED_ALLOWED_PORTS` | cualquiera, separados por coma | `UrlPolicy::withAllowedPorts()` |
| `EMBED_FACEBOOK_TOKEN` | ninguno | `facebook:token` |
| `EMBED_INSTAGRAM_TOKEN` | ninguno | `instagram:token` |
| `EMBED_TWITTER_TOKEN` | ninguno | `twitter:token` |
| `EMBED_TWITCH_PARENT` | ninguno | `twitch:parent` |
| `EMBED_MASTODON_IFRAME` | `false` | `mastodon:iframe` |

También puedes cambiar la sección en `src/app.rs` con `config.section_mut::<EmbedConfig>()`. Sin la feature, `EmbedConfig` es una estructura normal y no lee el entorno.

### Cambiar el servicio

Para añadir un adaptador, un detector o ajustes que no salen del entorno, registra tu propio `Embed`. Los servicios de tu aplicación se registran después de los del paquete, así que el tuyo reemplaza al suyo, y la fachada lo usa:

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

## Adaptadores y detectores propios

Un adaptador implementa solo lo que cambia; el resto usa la detección genérica:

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

Y un detector propio devuelve un valor JSON:

```rust
use serde_json::json;

let embed = embed_kit::Embed::new().detector("comments", |info| {
    json!(info.document().select("#comments .comment").nodes().len())
});
```

## Seguridad (SSRF)

Como en Embed 4.8, por defecto solo se piden URLs `http` y `https` cuyo host resuelve a direcciones públicas. La política (`UrlPolicy`) se aplica antes de cada petición y de cada redirección, y la conexión queda fijada a las direcciones comprobadas, así que una segunda respuesta de DNS no la puede mover a la red interna. También bloquea credenciales en la URL, puertos no permitidos, las formas raras de escribir `127.0.0.1` (`2130706433`, `0x7f.1`, `[::ffff:7f00:1]`...) y quita `Authorization` y `Cookie` cuando una redirección cambia de host.

Un bloqueo es `EmbedError::Blocked` y un fallo de red es `EmbedError::Network`. Con la feature `laravel`, devueltos con `?` desde un handler responden 422 y 502.

La política es la misma con cualquier transporte: el núcleo con `reqwest`, el cliente de Laravel Rust o uno tuyo reciben las direcciones ya comprobadas y no vuelven a resolver el host.

## Adaptadores incluidos

Los mismos 24 de PHP, en el mismo orden, para 26 hosts (y sus subdominios): slides.com, pinterest.com, flickr.com, snipplr.com, play.cadenaser.com, ideone.com, gist.github.com, github.com, wikipedia.org, archive.org, facebook.com, instagram.com, imageshack.com, youtube.com, vimeo.com, twitch.tv, kick.com, bandcamp.com, twitter.com y x.com, bilibili.com, youku.com y tudou.com, music.163.com, v.qq.com y drive.google.com.

## Equivalencias PHP → Rust

| PHP | Rust |
| --- | --- |
| `$embed = new Embed();` | `Embed::new()`, `Embed::with_config(&config)`; en Laravel Rust, `Inject<Embed>` o `laravel::resolve::<Embed>()` |
| `$embed->get($url)` | `embed.get(url).await?`; en Laravel Rust, también `embed_kit::get(url).await?` |
| `$embed->getMulti($a, $b)` | `embed.get_multi([a, b]).await?` o `embed_kit::get_multi([a, b]).await?` |
| `$embed->setSettings([...])` | `Embed::setting(key, value)`, `Embed::settings(Settings)` o, en Laravel Rust, variables `EMBED_*` |
| `$info->title` | `info.title()` |
| `$info->authorName` | `info.author_name()` |
| `$info->publishedTime` (`DateTime`) | `info.published_time()` (`jiff::ZonedDateTime`, el mismo tipo que `laravel::time::ZonedDateTime`) |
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
| `$crawler->setUrlPolicy($policy)` | `Embed::url_policy(policy)` o `EMBED_ALLOWED_*` |
| `new Crawler($psr18Client)` | `Embed::transport(MiTransporte)` |
| `['timeout' => 5, 'follow_location' => false]` | `Embed::new().timeout(...).follow_redirects(false)` o `EmbedConfig { .. }` |
| `UrlPolicy::default()->withAllowedHosts('a', '*.b')` | `UrlPolicy::default().with_allowed_hosts(["a", "*.b"])` |
| `BlockedRequestException` | `EmbedError::Blocked { reason, .. }` (422) |
| `NetworkException` | `EmbedError::Network { .. }` (502) |
| `Embed\Http\FileClient` en tests | `embed_kit::Fake`, o `client::fake()` de Laravel Rust |

## Diferencias conocidas

El port reproduce los snapshots de la suite de PHP: de las 87 páginas grabadas, 84 dan exactamente el mismo resultado, campo por campo. Las diferencias que quedan vienen de las bibliotecas de base, no de Embed, y están listadas en `tests/pages.rs`:

- **El HTML se lee con html5ever** (el parser HTML5 de los navegadores) en lugar de libxml (HTML4). En una página de Tumblr con un segundo `<html lang="en">`, Rust lee el idioma y PHP no; en una página de Pinterest de 457 KB, libxml pierde el `<link>` de oEmbed y el JSON-LD del final del `<body>`, y Rust los encuentra. libxml también corta un `<script>` en la primera `</` de una cadena JavaScript. Para parecerse a libxml, el documento se lee sin scripts: el contenido de `<noscript>` es HTML (así se encuentra un `<meta http-equiv="refresh">` dentro de él), y el `<title>` cuenta aunque haya quedado fuera de `<head>`.
- **Las codificaciones son las de WHATWG** (`encoding_rs`) y no las de `mbstring`: en Shift_JIS, `0x8160` es `～` (U+FF5E) y no `〜` (U+301C).
- **`Document::select` usa selectores CSS**, no XPath.
- **Las cookies viven solo durante una cadena de redirecciones**; no hay `cookies_path` en disco.
- **No se usan proxies del entorno** (`http_proxy`), porque la conexión va fijada a la dirección comprobada.
- **`EMBED_VERIFY_SSL` es un único interruptor** en lugar de `ssl_verify_host` y `ssl_verify_peer`. No hay códigos de error de cURL (6, 28, 47): los errores son `EmbedError`.
- **Si falla la petición de oEmbed o de la API de un sitio**, el resultado queda vacío y el error se informa con `tracing` (y con `laravel::report` dentro de una aplicación Laravel Rust), como hacía PHP sin lanzar la excepción.
- **Una fecha que sale de la ruta** (`/2024/05/01/...`) queda a medianoche UTC; PHP le ponía la hora del momento.
- **Una URL sin ruta se escribe con `/` final** (`https://example.com/`), como hace el crate `url`.
- **Un detector propio devuelve un `serde_json::Value`**. Si se llama como una propiedad (`title`, `image`...) y el valor encaja en su tipo, la reemplaza.
- **`Adapter::api` recibe un `Page`** (URL, URL pedida, estado y ajustes) y no el extractor, porque el HTML parseado no se puede compartir entre hilos mientras espera la petición. Por lo mismo, `Extractor` es `Send` pero no `Sync`.
- **Una redirección por `<meta refresh>` a algo que no es http** se ignora en lugar de fallar, y una URL con `\` se lee como la leería un navegador (`http://a.com\@b` va a `a.com`).
- **Solo `GET`**: Embed no necesita otros métodos, así que no se portó el cambio de `POST` a `GET` en las redirecciones del cliente cURL.
- **Nombre de la biblioteca**: el paquete es `embed-kit` y se importa como `embed_kit`. Si prefieres escribir `embed::...`, renómbralo en tu `Cargo.toml` con `embed = { package = "embed-kit", version = "0.1" }`. `laravel-rust` tiene un módulo `laravel::embed` y una macro `laravel::embed!`, para incrustar archivos en el binario, que no tienen nada que ver con este paquete.
- **Sin `cookies_path` ni cliente PSR-18**: el equivalente de pasar otro cliente a `Crawler` es implementar el trait `Transport` y dárselo con `Embed::transport(...)`.

## Tests

```shell
cargo test
cargo test --features laravel
```

Los tests no usan la red: las páginas se sirven con `embed_kit::Fake` desde las grabaciones de la suite de PHP (`tests/fixtures/cache`) y se comparan con sus resultados (`tests/fixtures/expected`). Las pruebas del cliente HTTP (redirecciones, cookies, `Referer`, tiempo límite, DNS rebinding) usan un servidor local en `127.0.0.1`. Con `--features laravel` se suman las del paquete en una aplicación Laravel Rust (`tests/package.rs`): proveedor, configuración, fachada, comando, `client::fake()` y el cliente de Laravel contra el servidor local.

## Licencia

MIT, como el original. Embed es de [Óscar Otero](https://oscarotero.com); este port mantiene su licencia y su autoría (ver `LICENSE`).
