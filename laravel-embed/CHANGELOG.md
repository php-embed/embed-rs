# Changelog

Todos los cambios de `laravel-embed`, por día.

## [0.1.3] - 2026-12-29

### Fixed

- Uses embed-kit 0.1.3, which fixes the resolution of relative URLs: query-only and fragment-only URLs refer to the current page, and URLs ending in `/` keep the trailing slash.

## [0.1.2] - 2026-12-06

### Corregido

- Se quitó una línea repetida del CHANGELOG. No hay cambios de código.

## [0.1.1] - 2026-12-06

### Cambiado

- El README incluye la sección de autores: Oscar Otero y Vítor de Oliveira.

## [0.1.0] - 2026-12-05

Primera versión: envoltorio fino de [embed-kit](https://crates.io/crates/embed-kit) 0.1 con la feature `laravel`, para instalarlo en una aplicación de Laravel Rust con `cargo add laravel-embed`.

### Añadido

- El crate `laravel-embed` (se importa como `laravel_embed`), que depende de `embed-kit` con la feature `laravel` y reexporta su API: el proveedor `EmbedServiceProvider`, la fachada `get` y `get_multi`, la sección de configuración `EmbedConfig`, el comando `embed:get` y los tipos del núcleo.
