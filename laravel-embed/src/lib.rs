//! # laravel-embed
//!
//! [Laravel Rust](https://laravel.com/rust/docs) integration for
//! [embed-kit](https://docs.rs/embed-kit): get the information of any web page (title, description,
//! image, embed code, oEmbed, Open Graph, Twitter Cards, JSON-LD, and HTML).
//!
//! This crate is a thin wrapper. It depends on `embed-kit` with the `laravel` feature and
//! re-exports that API, so `cargo add laravel-embed` and registering the provider is enough.
//!
//! Install the provider in `src/app.rs` and call [`get`] as you'd call `client::get`:
//!
//! ```ignore
//! use laravel::Application;
//!
//! Application::configure()
//!     .with_providers(|providers| {
//!         providers.add(laravel_embed::EmbedServiceProvider);
//!     });
//! ```
//!
//! ```ignore
//! # async fn example() -> laravel::Result<()> {
//! let info = laravel_embed::get("https://www.youtube.com/watch?v=eiHXASgRTcA").await?;
//! # Ok(()) }
//! ```
//!
//! Applications that do not use Laravel Rust should depend on [`embed_kit`](embed_kit) directly,
//! without this crate.

pub use embed_kit::*;

/// The examples of the README compile as doc tests.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;

#[cfg(test)]
mod tests {
    use super::{Embed, EmbedConfig, EmbedServiceProvider, Extractor};

    #[test]
    fn reexports_the_laravel_integration() {
        let _provider = EmbedServiceProvider;
        let _ = std::any::type_name::<Embed>();
        let _ = std::any::type_name::<EmbedConfig>();
        let _ = std::any::type_name::<Extractor>();
    }

    #[allow(dead_code)]
    async fn facade(url: &str) {
        let _ = super::get(url).await;
        let _ = super::get_multi([url]).await;
    }
}
