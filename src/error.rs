//! The error type of the crate's fallible functions.

use std::error;
use std::fmt;

/// An error the crate returns, a variant per cause.
#[derive(Debug)]
#[non_exhaustive]
pub enum Error {}

impl fmt::Display for Error {
    fn fmt(&self, _: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {}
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
