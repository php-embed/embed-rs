# Changelog

Todos los cambios de `laravel-embed`, por día.

## [0.1.0] - 2026-12-05

Primera versión: port de [php-embed/Embed](https://github.com/php-embed/Embed) 4.8.0 a un paquete de Laravel Rust 0.2.

### Añadido

- `EmbedServiceProvider`, con la sección de configuración `EmbedConfig` (variables `EMBED_*`), el servicio `Embed` como singleton y el comando `embed:get`.
- La fachada `embed::get(url)` y `embed::get_multi(urls)`.
- `Extractor` con las 19 propiedades de PHP en el mismo orden y caché, detectores propios, `Serialize` y `to_json()`.
- Las fuentes `Metas`, `OEmbed` (con los 742 proveedores de `oembed.json`), `LinkedData` con el expansor JSON-LD y el vocabulario de schema.org sin red, `Document` y `QueryResult`.
- Los 19 detectores genéricos y los 24 adaptadores de PHP para 26 hosts.
- `UrlPolicy` e `IpClassifier` contra SSRF: validación en cada redirección, conexión fijada a la dirección comprobada, bloqueo de credenciales, puertos y formas alternativas de escribir direcciones privadas.
- `Crawler` sobre el cliente HTTP de Laravel Rust, con redirecciones manuales, tiempo límite total, cookies por cadena y la regla de `Referer` de PHP.
- La suite de PHP portada a Rust, sin red: 87 páginas grabadas comparadas con los snapshots de PHP y los tests de política, cliente, adaptadores y paquete.
