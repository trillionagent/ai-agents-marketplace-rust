use std::fmt;

/// Everything that can go wrong. Match on the variant, or use [`Error::status`] for the HTTP status.
///
/// The enum is `#[non_exhaustive]`: new variants may be added in a minor release, so keep a
/// catch-all arm.
#[derive(Debug)]
#[non_exhaustive]
pub enum Error {
    /// No API key was given (or `AI_AGENTS_MARKETPLACE_API_KEY` is not set).
    MissingApiKey,
    /// `search` was called with an empty query; the API was not called.
    EmptyQuery,
    /// The key is missing, wrong, or not subscribed to the API (HTTP 401 or 403).
    Authentication { status: u16, message: String },
    /// The plan limit was reached (HTTP 429). `retry_after` is the wait in seconds, when given.
    RateLimit {
        status: u16,
        message: String,
        retry_after: Option<f64>,
    },
    /// The API could not be reached: network error or timeout.
    Connection(String),
    /// Any other error status.
    Api { status: u16, message: String },
    /// The API answered with success, but the body was not the JSON shape that was expected.
    InvalidResponse(String),
}

impl Error {
    /// The HTTP status, for errors that came from an API response.
    pub fn status(&self) -> Option<u16> {
        match self {
            Error::Authentication { status, .. }
            | Error::RateLimit { status, .. }
            | Error::Api { status, .. } => Some(*status),
            _ => None,
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::MissingApiKey => write!(
                f,
                "An API key is required: pass one to Client::new or set AI_AGENTS_MARKETPLACE_API_KEY"
            ),
            Error::EmptyQuery => write!(f, "query must not be empty"),
            Error::Authentication { status, message } => {
                write!(f, "authentication failed (HTTP {status}): {message}")
            }
            Error::RateLimit {
                status,
                message,
                retry_after,
            } => match retry_after {
                Some(seconds) => write!(
                    f,
                    "rate limit reached (HTTP {status}): {message} (retry after {seconds} s)"
                ),
                None => write!(f, "rate limit reached (HTTP {status}): {message}"),
            },
            Error::Connection(message) => write!(f, "{message}"),
            Error::Api { status, message } => write!(f, "API error (HTTP {status}): {message}"),
            Error::InvalidResponse(message) => write!(f, "{message}"),
        }
    }
}

impl std::error::Error for Error {}
