# Changelog

Todos los cambios de `embed-kit`, por día.

## [0.1.3] - 2026-12-29

### Fixed

- Relative URLs with only a query (`?page=2`) or a fragment are resolved against the page instead of the root of the site, and relative URLs ending in `/` keep the trailing slash, as in php-embed/Embed 4.8.2.

## [0.1.2] - 2026-12-06

### Corregido

- Se quitó una línea repetida del CHANGELOG. No hay cambios de código.

## [0.1.1] - 2026-12-06

### Cambiado

- El README está en inglés. La autoría se atribuye a Oscar Otero y a Vítor de Oliveira.

## [0.1.0] - 2026-12-05

Primera versión: port de [php-embed/Embed](https://github.com/php-embed/Embed) 4.8.0 a Rust. Funciona solo y, con la feature `laravel`, como paquete de Laravel Rust 0.2.

### Añadido

- El paquete `embed-kit` (repositorio [php-embed/embed-rs](https://github.com/php-embed/embed-rs)), que se importa como `embed_kit`, con los metadatos para publicarlo en crates.io.
- Un núcleo sin Laravel Rust, activo por defecto: `Embed::new()` y `Embed::with_config(&EmbedConfig)`, con métodos para el tiempo límite, la conexión, el `User-Agent`, las redirecciones, TLS, la política, las cabeceras y los ajustes, más `get` y `get_multi`.
- El trait `Transport` para mandar las peticiones como quieras, con `ReqwestTransport` (por defecto, sobre `reqwest` y rustls) y `Fake` para tests sin red.
- La feature `laravel`: `EmbedServiceProvider`, con la sección de configuración `EmbedConfig` (variables `EMBED_*`), el servicio `Embed` como singleton y el comando `embed:get`; la fachada `embed::get(url)` y `embed::get_multi(urls)`; los estados 422 y 502 de `EmbedError`; y `LaravelTransport`, que se usa solo dentro de una aplicación para que `client::fake()` intercepte las peticiones.
- El ejemplo `examples/standalone.rs`, sin Laravel.
- `Extractor` con las 19 propiedades de PHP en el mismo orden y caché, detectores propios, `Serialize` y `to_json()`.
- Las fuentes `Metas`, `OEmbed` (con los 742 proveedores de `oembed.json`), `LinkedData` con el expansor JSON-LD y el vocabulario de schema.org sin red, `Document` y `QueryResult`.
- Los 19 detectores genéricos y los 24 adaptadores de PHP para 26 hosts.
- `UrlPolicy` e `IpClassifier` contra SSRF: validación en cada redirección, conexión fijada a la dirección comprobada con cualquier transporte, bloqueo de credenciales, puertos y formas alternativas de escribir direcciones privadas.
- `Crawler` con redirecciones manuales, tiempo límite total, cookies por cadena y la regla de `Referer` de PHP.
- La suite de PHP portada a Rust, sin red y sin Laravel Rust: 87 páginas grabadas comparadas con los snapshots de PHP y los tests de política, cliente y adaptadores; con la feature, también los del paquete en una aplicación.
