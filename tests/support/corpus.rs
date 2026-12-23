use std::collections::BTreeMap;
use std::error;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

const CORPUS: &str = "tests/data/corpus";

/// The names Windows reserves for its devices.
const WINDOWS_DEVICES: [&str; 22] = [
    "aux", "con", "nul", "prn", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8",
    "com9", "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9",
];

/// A case of the corpus: a request, with the line the reference answered it
/// with.
#[derive(Debug)]
pub(crate) struct Case {
    /// The method's name and the case's, as `sendMessage/plain`.
    pub(crate) name: String,
    /// The method's name as the Bot API's documentation writes it.
    pub(crate) method: String,
    pub(crate) field: Vec<u8>,
    /// The field's entities, empty where the case gives none.
    pub(crate) entities: Vec<u8>,
    /// The reference's line, its line feed included.
    pub(crate) verdict: Vec<u8>,
}

#[derive(Debug)]
pub(crate) enum Error {
    Io { path: PathBuf, source: io::Error },
    Missing { path: PathBuf },
    Reserved { path: PathBuf },
    Unexpected { path: PathBuf },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { path, .. } => write!(f, "cannot read '{}'", path.display()),
            Self::Missing { path } => write!(f, "the corpus lacks '{}'", path.display()),
            Self::Reserved { path } => {
                write!(f, "'{}' takes a name Windows reserves", path.display())
            }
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
            Self::Missing { .. } | Self::Reserved { .. } | Self::Unexpected { .. } => None,
        }
    }
}

/// Reads each case of the corpus of the package in `package`, a folder per
/// method, each case its field in `<case>.text`, its entities, where it gives
/// any, in `<case>.entities`, and its line in `<case>.verdict`, sorted by name.
pub(crate) fn read(package: &Path) -> Result<Vec<Case>, Error> {
    let mut cases = Vec::new();
    for folder in entries(&package.join(CORPUS))? {
        let method = name_of(&folder)?.to_owned();
        let mut fields = BTreeMap::new();
        let mut entities = BTreeMap::new();
        let mut verdicts = BTreeMap::new();
        for file in entries(&folder)? {
            let name = name_of(&file)?;
            if windows_reserves(name) {
                return Err(Error::Reserved { path: file.clone() });
            }
            let unexpected = || Error::Unexpected { path: file.clone() };
            let (stem, extension) = name.rsplit_once('.').ok_or_else(unexpected)?;
            let files = match extension {
                "text" => &mut fields,
                "entities" => &mut entities,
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
                entities: entities.remove(&stem).unwrap_or_default(),
                field,
                verdict,
            });
        }
        if let Some(stem) = verdicts.keys().chain(entities.keys()).next() {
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

/// Returns whether Windows reserves a file's name, as it reserves each device's
/// name with any extension.
fn windows_reserves(name: &str) -> bool {
    let device = name.split('.').next().unwrap_or_default();
    WINDOWS_DEVICES
        .iter()
        .any(|reserved| device.eq_ignore_ascii_case(reserved))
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
    fn read_gives_each_case_with_its_field_its_entities_and_its_line_in_order() {
        let root = tempfile::tempdir().expect("a temporary folder");
        write(
            root.path(),
            &[
                ("sendMessage/b.text", b"\xff"),
                ("sendMessage/b.entities", b"[1]"),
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
                    case.entities.as_slice(),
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
                    b"".as_slice(),
                    b"[]\n".as_slice()
                ),
                (
                    "sendMessage/b",
                    "sendMessage",
                    b"\xff".as_slice(),
                    b"[1]".as_slice(),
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
            (
                "entities without their field",
                "sendMessage/a.entities",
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
    fn windows_reserves_a_devices_name_with_any_extension_in_any_case() {
        for (name, reserved) in [
            ("nul.text", true),
            ("NUL.verdict", true),
            ("Aux.text", true),
            ("com1.text", true),
            ("lpt9.verdict", true),
            ("con.tar.text", true),
            ("nul_alone.text", false),
            ("console.text", false),
            ("com10.text", false),
        ] {
            assert_eq!(windows_reserves(name), reserved, "{name}");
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
