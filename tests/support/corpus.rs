use std::collections::BTreeMap;
use std::error;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

const CORPUS: &str = "tests/data/corpus";

/// A case of the corpus: the field of a request of its method, with the line
/// the reference answered the request with.
#[derive(Debug)]
pub(crate) struct Case {
    /// The method's name and the case's, as `sendMessage/plain`.
    pub(crate) name: String,
    /// The method's name as the Bot API's documentation writes it.
    pub(crate) method: String,
    pub(crate) field: Vec<u8>,
    /// The reference's line, its line feed included.
    pub(crate) verdict: Vec<u8>,
}

#[derive(Debug)]
pub(crate) enum Error {
    Io { path: PathBuf, source: io::Error },
    Missing { path: PathBuf },
    Unexpected { path: PathBuf },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { path, .. } => write!(f, "cannot read '{}'", path.display()),
            Self::Missing { path } => write!(f, "the corpus lacks '{}'", path.display()),
            Self::Unexpected { path } => {
                write!(f, "'{}' is no part of a case", path.display())
            }
        }
    }
}

impl error::Error for Error {
    fn source(&self) -> Option<&(dyn error::Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            Self::Missing { .. } | Self::Unexpected { .. } => None,
        }
    }
}

/// Reads each case of the corpus of the package in `package`, a folder per
/// method, each case its field in `<case>.text` beside its line in
/// `<case>.verdict`, sorted by name.
pub(crate) fn read(package: &Path) -> Result<Vec<Case>, Error> {
    let mut cases = Vec::new();
    for folder in entries(&package.join(CORPUS))? {
        let method = name_of(&folder)?.to_owned();
        let mut fields = BTreeMap::new();
        let mut verdicts = BTreeMap::new();
        for file in entries(&folder)? {
            let unexpected = || Error::Unexpected { path: file.clone() };
            let (stem, extension) = name_of(&file)?.rsplit_once('.').ok_or_else(unexpected)?;
            let files = match extension {
                "text" => &mut fields,
                "verdict" => &mut verdicts,
                _ => return Err(unexpected()),
            };
            let bytes = fs::read(&file).map_err(|source| Error::Io {
                path: file.clone(),
                source,
            })?;
            files.insert(stem.to_owned(), bytes);
        }

        for (stem, field) in fields {
            let verdict = verdicts.remove(&stem).ok_or_else(|| Error::Missing {
                path: folder.join(format!("{stem}.verdict")),
            })?;
            cases.push(Case {
                name: format!("{method}/{stem}"),
                method: method.clone(),
                field,
                verdict,
            });
        }
        if let Some(stem) = verdicts.keys().next() {
            return Err(Error::Missing {
                path: folder.join(format!("{stem}.text")),
            });
        }
    }
    Ok(cases)
}

/// Returns the paths in `folder`, sorted.
fn entries(folder: &Path) -> Result<Vec<PathBuf>, Error> {
    let io_error = |source| Error::Io {
        path: folder.to_owned(),
        source,
    };
    let mut paths = fs::read_dir(folder)
        .map_err(io_error)?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<io::Result<Vec<_>>>()
        .map_err(io_error)?;
    paths.sort();
    Ok(paths)
}

fn name_of(path: &Path) -> Result<&str, Error> {
    path.file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| Error::Unexpected {
            path: path.to_owned(),
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(root: &Path, files: &[(&str, &[u8])]) {
        for (name, bytes) in files {
            let path = root.join(CORPUS).join(name);
            fs::create_dir_all(path.parent().expect("a file's folder")).expect("a folder");
            fs::write(path, bytes).expect("a file");
        }
    }

    #[test]
    fn read_gives_each_case_with_its_field_and_its_line_in_order() {
        let root = tempfile::tempdir().expect("a temporary folder");
        write(
            root.path(),
            &[
                ("sendMessage/b.text", b"\xff"),
                ("sendMessage/b.verdict", b"{}\n"),
                ("sendMessage/a.text", b""),
                ("sendMessage/a.verdict", b"[]\n"),
            ],
        );

        let cases = read(root.path()).expect("the cases");

        let found: Vec<_> = cases
            .iter()
            .map(|case| {
                (
                    case.name.as_str(),
                    case.method.as_str(),
                    case.field.as_slice(),
                    case.verdict.as_slice(),
                )
            })
            .collect();
        assert_eq!(
            found,
            [
                (
                    "sendMessage/a",
                    "sendMessage",
                    b"".as_slice(),
                    b"[]\n".as_slice()
                ),
                (
                    "sendMessage/b",
                    "sendMessage",
                    b"\xff".as_slice(),
                    b"{}\n".as_slice()
                ),
            ]
        );
    }

    #[test]
    fn read_fails_naming_the_file_a_case_lacks() {
        for (case, file, lacking) in [
            (
                "a field without its line",
                "sendMessage/a.text",
                "a.verdict",
            ),
            (
                "a line without its field",
                "sendMessage/a.verdict",
                "a.text",
            ),
        ] {
            let root = tempfile::tempdir().expect("a temporary folder");
            write(root.path(), &[(file, b"")]);

            let err = read(root.path()).expect_err(case);

            let expected = root.path().join(CORPUS).join("sendMessage").join(lacking);
            assert!(
                matches!(err, Error::Missing { ref path } if *path == expected),
                "{case}: {err:?}"
            );
        }
    }

    #[test]
    fn read_fails_naming_a_file_that_is_no_part_of_a_case() {
        let root = tempfile::tempdir().expect("a temporary folder");
        write(root.path(), &[("sendMessage/notes.md", b"")]);

        let err = read(root.path()).expect_err("a file that is no part of a case");

        let expected = root.path().join(CORPUS).join("sendMessage/notes.md");
        assert!(matches!(err, Error::Unexpected { ref path } if *path == expected));
    }
}
