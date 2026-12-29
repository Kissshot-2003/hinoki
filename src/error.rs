//! Public error type returned by fallible [`App`](crate::App) operations.

use std::fmt;
use std::path::PathBuf;

/// Error returned by fallible [`App`](crate::App) methods.
///
/// The enum is `#[non_exhaustive]`: always include a `_` arm when matching so
/// new variants can be added without a breaking change.
#[derive(Debug)]
#[non_exhaustive]
pub enum Error {
    /// An argument violated the API contract (unknown node or property, invalid
    /// size, unsupported kind, ...).
    InvalidInput(String),
    /// A tree patch was rejected. Transactional patches leave the tree unchanged.
    Patch(String),
    /// A file could not be read or written.
    Io {
        /// The file involved, when known.
        path: Option<PathBuf>,
        /// The underlying OS error.
        source: std::io::Error,
    },
    /// JSON input (patch, tree or trace line) could not be parsed or serialized.
    Json {
        /// What was being parsed, for example `"invalid patch JSON"`.
        context: &'static str,
        /// The underlying JSON error.
        source: serde_json::Error,
    },
    /// A font, icon or rendered image could not be loaded, decoded or encoded.
    Resource(String),
    /// A window command was rejected by the window layer.
    Window(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::InvalidInput(msg) => write!(f, "invalid input: {msg}"),
            Error::Patch(msg) => write!(f, "patch error: {msg}"),
            Error::Io {
                path: Some(path),
                source,
            } => write!(f, "io error on {}: {source}", path.display()),
            Error::Io { path: None, source } => write!(f, "io error: {source}"),
            Error::Json { context, source } => write!(f, "{context}: {source}"),
            Error::Resource(msg) => write!(f, "resource error: {msg}"),
            Error::Window(msg) => write!(f, "window error: {msg}"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Error::Io { source, .. } => Some(source),
            Error::Json { source, .. } => Some(source),
            _ => None,
        }
    }
}

impl From<std::io::Error> for Error {
    fn from(source: std::io::Error) -> Self {
        Error::Io { path: None, source }
    }
}

impl From<serde_json::Error> for Error {
    fn from(source: serde_json::Error) -> Self {
        Error::Json {
            context: "JSON error",
            source,
        }
    }
}
