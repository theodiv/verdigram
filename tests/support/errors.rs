//! Errors written out with their causes, for a failing test's message.

use std::error;

/// Writes `err` followed by each of its causes.
pub(crate) fn report(err: &dyn error::Error) -> String {
    let mut text = err.to_string();
    let mut source = err.source();
    while let Some(cause) = source {
        text.push_str(": ");
        text.push_str(&cause.to_string());
        source = cause.source();
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::fmt;
    use std::io;

    #[derive(Debug)]
    struct Wrapper(io::Error);

    impl fmt::Display for Wrapper {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("cannot run git")
        }
    }

    impl error::Error for Wrapper {
        fn source(&self) -> Option<&(dyn error::Error + 'static)> {
            Some(&self.0)
        }
    }

    #[test]
    fn a_report_names_each_cause_after_the_error() {
        let err = Wrapper(io::Error::new(io::ErrorKind::NotFound, "no such file"));

        assert_eq!(report(&err), "cannot run git: no such file");
    }
}
