# Embed para Laravel Rust

`laravel-embed` obtiene la información de cualquier página web (título, descripción, imagen, código para incrustar, autor, fecha de publicación, idiomas, feeds...) a partir de su oEmbed, Open Graph, Twitter Cards, JSON-LD y HTML.

Es el port a Rust de [php-embed/Embed](https://github.com/php-embed/Embed) 4.8.0, de Óscar Otero, escrito como un [paquete de Laravel Rust](https://laravel.com/rust/docs/packages): trae su sección de configuración, su servicio en el contenedor, una fachada `embed::get` y el comando `embed:get`.

- Paquete de Cargo: `laravel-embed`. Biblioteca: `embed`.
- Laravel Rust 0.2. Rust 1.99 o más nuevo (edición 2024).
- Las peticiones salen por el cliente HTTP de Laravel Rust, así que `client::fake()` las intercepta en tus tests.

## Instalación en una aplicación Laravel Rust

Desde la carpeta de tu aplicación, añade el paquete. Mientras no esté publicado en crates.io, apunta a la carpeta local:

```shell
cargo add --path ../embed-rs
```

Después registra el proveedor en `src/app.rs`:

```rust,ignore
use laravel::Application;

Application::configure()
    .with_providers(|providers| {
        providers.add(embed::EmbedServiceProvider);
    })
```

El proveedor añade:

| Qué | Dónde |
| --- | --- |
| La sección de configuración `EmbedConfig`, leída de variables `EMBED_*` | `app.config().section::<EmbedConfig>()` o `Section<EmbedConfig>` |
| El servicio `Embed` como singleton | `Inject<Embed>` en handlers, `laravel::resolve::<Embed>()` en cualquier parte |
| La fachada | `embed::get(url)` y `embed::get_multi(urls)` |
| El comando | `laravel embed:get <url> [--json]` |

No hace falta activar ninguna feature de `laravel-rust`: Cargo une las del paquete con las de tu aplicación.

## Uso

### La fachada

Igual que `client::get`, en un handler, un comando o una tarea:

```rust,no_run
# async fn example() -> laravel::Result<()> {
let info = embed::get("https://www.youtube.com/watch?v=eiHXASgRTcA").await?;

info.title();         // Option<&str>
info.description();   // Option<&str>
info.url();           // &Url, la URL canónica
info.image();         // Option<&Url>
info.code();          // Option<&EmbedCode>, con html, width, height y ratio
info.author_name();   // Option<&str>
info.provider_name(); // &str
info.published_time(); // Option<&ZonedDateTime>
# Ok(()) }
```

Varias páginas a la vez, en el mismo orden:

```rust,no_run
# async fn example() -> laravel::Result<()> {
let infos = embed::get_multi(["https://vimeo.com/235352744", "https://github.com/oscarotero"]).await?;
# Ok(()) }
```

### En un handler

```rust,ignore
use laravel::prelude::*;

pub async fn preview(embed: Inject<embed::Embed>) -> laravel::Result<Json<serde_json::Value>> {
    let info = embed.get("https://vimeo.com/235352744").await?;

    Ok(Json(info.to_json()))
}
```

`Extractor` implementa `Serialize`, así que también puedes devolver `Json(info)`. Las claves van en snake_case (`author_name`, `published_time`...).

### Desde la consola

```shell
laravel embed:get https://vimeo.com/235352744
laravel embed:get https://vimeo.com/235352744 --json
```

### Los datos de cada fuente

Además de las propiedades ya resueltas, puedes leer cada fuente directamente:

```rust,no_run
use embed::Source;

# async fn example() -> laravel::Result<()> {
let info = embed::get("https://www.youtube.com/watch?v=eiHXASgRTcA").await?;

info.metas().str("og:title");                  // Open Graph, Twitter Cards y metas
info.oembed().str("author_name");              // oEmbed
info.oembed().int("width");
info.linked_data().str("author.name");         // JSON-LD, con rutas separadas por punto
info.document().select("article p").str(None); // el HTML, con selectores CSS
info.api().str("title");                       // la API propia del sitio, si tiene adaptador
info.get("providerName");                      // cualquier propiedad por nombre, como JSON
# Ok(()) }
```

## Configuración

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

También puedes cambiar la sección en `src/app.rs` con `config.section_mut::<EmbedConfig>()`.

### Cambiar el servicio

Para añadir un adaptador, un detector o ajustes que no salen del entorno, registra tu propio `Embed`. Los servicios de tu aplicación se registran después de los del paquete, así que el tuyo reemplaza al suyo, y la fachada lo usa:

```rust,ignore
use embed::{Embed, EmbedConfig};

Application::configure()
    .with_providers(|providers| {
        providers.add(embed::EmbedServiceProvider);
    })
    .with_services(|app| {
        app.singleton(async |app| {
            let config = app.config().section::<EmbedConfig>();

            Ok(Embed::new(config)
                .adapter("intranet.example", Intranet)
                .setting("twitch:parent", "mi-sitio.example")
                .header("Referer", "https://mi-sitio.example/"))
        });
    })
```

Un adaptador implementa solo lo que cambia; el resto usa la detección genérica:

```rust
use embed::{Adapter, Extractor, detectors};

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

let embed = embed::Embed::default().detector("comments", |info| {
    json!(info.document().select("#comments .comment").nodes().len())
});
```

## Seguridad (SSRF)

Como en Embed 4.8, por defecto solo se piden URLs `http` y `https` cuyo host resuelve a direcciones públicas. La política (`UrlPolicy`) se aplica antes de cada petición y de cada redirección, y la conexión queda fijada a las direcciones comprobadas, así que una segunda respuesta de DNS no la puede mover a la red interna. También bloquea credenciales en la URL, puertos no permitidos, las formas raras de escribir `127.0.0.1` (`2130706433`, `0x7f.1`, `[::ffff:7f00:1]`...) y quita `Authorization` y `Cookie` cuando una redirección cambia de host.

Un bloqueo es `EmbedError::Blocked` y responde con estado 422. Un fallo de red es `EmbedError::Network` (502).

## Adaptadores incluidos

Los mismos 24 de PHP, en el mismo orden, para 26 hosts (y sus subdominios): slides.com, pinterest.com, flickr.com, snipplr.com, play.cadenaser.com, ideone.com, gist.github.com, github.com, wikipedia.org, archive.org, facebook.com, instagram.com, imageshack.com, youtube.com, vimeo.com, twitch.tv, kick.com, bandcamp.com, twitter.com y x.com, bilibili.com, youku.com y tudou.com, music.163.com, v.qq.com y drive.google.com.

## Equivalencias PHP → Rust

| PHP | Rust |
| --- | --- |
| `$embed = new Embed();` | `Inject<Embed>`, `laravel::resolve::<Embed>()` o `Embed::new(&config)` |
| `$embed->get($url)` | `embed::get(url).await?` o `embed.get(url).await?` |
| `$embed->getMulti($a, $b)` | `embed::get_multi([a, b]).await?` |
| `$embed->setSettings([...])` | `Embed::setting(key, value)`, `Embed::settings(Settings)` o variables `EMBED_*` |
| `$info->title` | `info.title()` |
| `$info->authorName` | `info.author_name()` |
| `$info->publishedTime` (`DateTime`) | `info.published_time()` (`laravel::time::ZonedDateTime`) |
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
| `UrlPolicy::default()->withAllowedHosts('a', '*.b')` | `UrlPolicy::default().with_allowed_hosts(["a", "*.b"])` |
| `BlockedRequestException` | `EmbedError::Blocked { reason, .. }` (422) |
| `NetworkException` | `EmbedError::Network { .. }` (502) |
| `Embed\Http\FileClient` en tests | `client::fake()` de Laravel Rust |

## Diferencias conocidas

El port reproduce los snapshots de la suite de PHP: de las 87 páginas grabadas, 84 dan exactamente el mismo resultado, campo por campo. Las diferencias que quedan vienen de las bibliotecas de base, no de Embed, y están listadas en `tests/pages.rs`:

- **El HTML se lee con html5ever** (el parser HTML5 de los navegadores) en lugar de libxml (HTML4). En una página de Tumblr con un segundo `<html lang="en">`, Rust lee el idioma y PHP no; en una página de Pinterest de 457 KB, libxml pierde el `<link>` de oEmbed y el JSON-LD del final del `<body>`, y Rust los encuentra. libxml también corta un `<script>` en la primera `</` de una cadena JavaScript. Para parecerse a libxml, el documento se lee sin scripts: el contenido de `<noscript>` es HTML (así se encuentra un `<meta http-equiv="refresh">` dentro de él), y el `<title>` cuenta aunque haya quedado fuera de `<head>`.
- **Las codificaciones son las de WHATWG** (`encoding_rs`) y no las de `mbstring`: en Shift_JIS, `0x8160` es `～` (U+FF5E) y no `〜` (U+301C).
- **`Document::select` usa selectores CSS**, no XPath.
- **Las cookies viven solo durante una cadena de redirecciones**; no hay `cookies_path` en disco.
- **No se usan proxies del entorno** (`http_proxy`), porque la conexión va fijada a la dirección comprobada.
- **`EMBED_VERIFY_SSL` es un único interruptor** en lugar de `ssl_verify_host` y `ssl_verify_peer`. No hay códigos de error de cURL (6, 28, 47): los errores son `EmbedError`.
- **Si falla la petición de oEmbed o de la API de un sitio**, el resultado queda vacío y el error se informa con `laravel::report`, como hacía PHP sin lanzar la excepción.
- **Una fecha que sale de la ruta** (`/2024/05/01/...`) queda a medianoche UTC; PHP le ponía la hora del momento.
- **Una URL sin ruta se escribe con `/` final** (`https://example.com/`), como hace el crate `url`.
- **Un detector propio devuelve un `serde_json::Value`**. Si se llama como una propiedad (`title`, `image`...) y el valor encaja en su tipo, la reemplaza.
- **`Adapter::api` recibe un `Page`** (URL, URL pedida, estado y ajustes) y no el extractor, porque el HTML parseado no se puede compartir entre hilos mientras espera la petición. Por lo mismo, `Extractor` es `Send` pero no `Sync`.
- **Una redirección por `<meta refresh>` a algo que no es http** se ignora en lugar de fallar, y una URL con `\` se lee como la leería un navegador (`http://a.com\@b` va a `a.com`).
- **Solo `GET`**: Embed no necesita otros métodos, así que no se portó el cambio de `POST` a `GET` en las redirecciones del cliente cURL.
- **Nombre del módulo**: `laravel-rust` también tiene un módulo `laravel::embed` y una macro `laravel::embed!`, para incrustar archivos en el binario. No tienen nada que ver con este paquete, y no chocan: este se usa como `embed::...`.

## Tests

```shell
cargo test
```

Los tests no usan la red: las páginas se sirven con `client::fake()` desde las grabaciones de la suite de PHP (`tests/fixtures/cache`) y se comparan con sus resultados (`tests/fixtures/expected`). Las pruebas del cliente HTTP (redirecciones, cookies, `Referer`, tiempo límite, DNS rebinding) usan un servidor local en `127.0.0.1`.

## Licencia

MIT, como el original. Embed es de [Óscar Otero](https://oscarotero.com); este port mantiene su licencia y su autoría (ver `LICENSE`).
