use std::error;
use std::fmt;

/// An error the crate returns, a variant per cause.
#[derive(Debug)]
#[non_exhaustive]
pub enum Error {
    /// A method's name that names no method a check covers, which parsing a
    /// [`Method`](crate::Method) refuses.
    #[non_exhaustive]
    UnsupportedMethod {
        /// The name as given, cut to its first 32 characters.
        name: String,
    },
}

impl Error {
    pub(crate) fn unsupported_method(name: &str) -> Self {
        // A name comes from input, so the error keeps no more of it than an
        // identifier's share.
        Self::UnsupportedMethod {
            name: name.chars().take(32).collect(),
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            // The name is escaped, so a line break or a control character in
            // it can neither forge a line nor reach a terminal.
            Self::UnsupportedMethod { name } => {
                write!(f, "unsupported method '{}'", name.escape_debug())
            }
        }
    }
}

impl error::Error for Error {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_is_an_error_a_caller_can_send_across_threads() {
        fn holds<E: error::Error + Send + Sync + 'static>() {}
        holds::<Error>();
    }
}
