//! The errors Embed returns.

/// Why a URL was refused before it was requested.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockReason {
    /// The scheme isn't `http` or `https`.
    Scheme,
    /// The host is missing, malformed, or carries credentials.
    Host,
    /// The port isn't allowed.
    Port,
    /// The host resolves to a private, loopback, or reserved address.
    NonPublicAddress,
    /// A redirect pointed to a URL that isn't allowed.
    Redirect,
}

impl BlockReason {
    /// The reason as the PHP version names it (`non_public_address`, ...).
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Scheme => "scheme",
            Self::Host => "host",
            Self::Port => "port",
            Self::NonPublicAddress => "non_public_address",
            Self::Redirect => "redirect",
        }
    }

    /// The message of the PHP version.
    pub fn message(self) -> &'static str {
        match self {
            Self::Scheme => "The URL scheme is not allowed.",
            Self::Host => "The URL host is not allowed.",
            Self::Port => "The URL port is not allowed.",
            Self::NonPublicAddress => "The URL resolves to a non-public address.",
            Self::Redirect => "The redirect target is not allowed.",
        }
    }
}

/// An error from Embed.
///
/// With the `laravel` feature, returned from a handler with `?`, a refused or invalid URL
/// answers `422`, and a page that couldn't be fetched answers `502`.
#[derive(Debug, thiserror::Error)]
#[cfg_attr(feature = "laravel", derive(laravel::errors::Status))]
pub enum EmbedError {
    /// The [`UrlPolicy`](crate::UrlPolicy) refused the URL, like PHP's `BlockedRequestException`.
    #[error("{message}")]
    #[cfg_attr(feature = "laravel", status(422))]
    Blocked {
        /// Why it was refused.
        reason: BlockReason,
        /// What happened.
        message: String,
        /// The URL that was refused.
        url: String,
    },

    /// The text isn't a URL Embed can request.
    #[error("The URL `{0}` is not valid.")]
    #[cfg_attr(feature = "laravel", status(422))]
    InvalidUrl(String),

    /// The request failed, like PHP's `NetworkException`.
    #[error("The request to {url} failed: {message}")]
    #[cfg_attr(feature = "laravel", status(502))]
    Network {
        /// The URL that was requested.
        url: String,
        /// What went wrong.
        message: String,
    },
}

impl EmbedError {
    /// An error for a refused URL.
    pub fn blocked(url: impl Into<String>, reason: BlockReason) -> Self {
        Self::Blocked {
            reason,
            message: reason.message().to_owned(),
            url: url.into(),
        }
    }

    /// An error for a failed request.
    pub fn network(url: impl Into<String>, message: impl Into<String>) -> Self {
        Self::Network {
            url: url.into(),
            message: message.into(),
        }
    }

    /// Whether the policy refused the URL.
    pub fn is_blocked(&self) -> bool {
        matches!(self, Self::Blocked { .. })
    }
}
