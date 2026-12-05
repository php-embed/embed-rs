//! A small JSON-LD expander, the Rust side of `Embed\JsonLd`.
//!
//! It never fetches a remote `@context`. Contexts that point to schema.org use the bundled
//! vocabulary (`{"@vocab": "http://schema.org/"}`), and any other remote context fails the
//! expansion, so a page can't make the server request URLs of its choosing.

mod document_loader;
mod expander;

pub use document_loader::{DocumentLoader, SCHEMA_CONTEXT};
pub use expander::expand;

/// Why a JSON-LD document couldn't be expanded.
#[derive(Debug, thiserror::Error)]
pub enum JsonLdError {
    /// The document has a value that JSON-LD doesn't allow.
    #[error("{0}")]
    Invalid(String),

    /// The document asks for a remote context, which is never loaded.
    #[error("Remote JSON-LD documents are not loaded.")]
    RemoteContext,
}
