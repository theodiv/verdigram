//! The project's citations of upstream source, held to the pinned checkout.

#[path = "../support/mod.rs"]
mod support;

mod citations;

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use citations::Upstream;
use support::errors::report;
use support::pins::{BOT_API_COMMIT, BOT_API_VERSION, TDLIB_COMMIT, TDLIB_VERSION};
use support::reference;

/// The extensions of the files whose comments may cite upstream source.
const SOURCES: [&str; 4] = ["rs", "cpp", "h", "hpp"];

#[test]
fn each_citation_names_a_declaration_of_its_pinned_file() {
    let package = Path::new(env!("CARGO_MANIFEST_DIR"));
    let checkout = package.join(reference::CHECKOUT);
    if !checkout.join(".git").exists() {
        // A clone without the submodules has nothing to check against.
        eprintln!(
            "the citations go unchecked: '{}' holds no checkout",
            checkout.display()
        );
        return;
    }
    for (path, commit, project, version) in [
        (
            checkout.clone(),
            BOT_API_COMMIT,
            "TelegramBotApi",
            BOT_API_VERSION,
        ),
        (checkout.join("td"), TDLIB_COMMIT, "TDLib", TDLIB_VERSION),
    ] {
        reference::check_checkout(&path, commit, project, version)
            .unwrap_or_else(|err| panic!("{}", report(&err)));
    }

    let mut upstream = Upstream::new(&checkout);
    let mut found = 0;
    let mut unresolved = Vec::new();
    for file in sources(package).expect("the package's sources") {
        let text = fs::read_to_string(&file).expect("a source file");
        let shown = file.strip_prefix(package).unwrap_or(&file).display();
        for citation in citations::find(&text) {
            found += 1;
            if let Err(err) = upstream.resolve(&citation) {
                let line = citation.line;
                unresolved.push(format!("{shown}:{line}: {citation}: {}", report(&err)));
            }
        }
    }

    assert!(found > 0, "found no citation in src/ or tests/");
    assert!(
        unresolved.is_empty(),
        "citations that name nothing of their pinned file:\n{}",
        unresolved.join("\n")
    );
}

/// Lists the files of `src/` and `tests/` whose comments may cite upstream
/// source, leaving out the test data.
fn sources(package: &Path) -> io::Result<Vec<PathBuf>> {
    let data = package.join("tests/data");
    let mut files = Vec::new();
    let mut folders = vec![package.join("src"), package.join("tests")];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(&folder)? {
            let path = entry?.path();
            if path.is_dir() {
                if path != data {
                    folders.push(path);
                }
            } else if path
                .extension()
                .and_then(|extension| extension.to_str())
                .is_some_and(|extension| SOURCES.contains(&extension))
            {
                files.push(path);
            }
        }
    }
    files.sort();
    Ok(files)
}
