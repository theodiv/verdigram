//! The project's citations of upstream source, held to the pinned checkout.

#[path = "../support/mod.rs"]
mod support;

mod citations;
mod declarations;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use citations::{Cited, Upstream};
use declarations::{Declarations, Name};
use support::errors::report;
use support::pins::{BOT_API_COMMIT, BOT_API_VERSION, TDLIB_COMMIT, TDLIB_VERSION};
use support::reference;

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

#[test]
fn each_cited_declaration_holds_its_pinned_code() {
    let package = Path::new(env!("CARGO_MANIFEST_DIR"));
    let checkout = package.join(reference::CHECKOUT);
    let pins = BTreeMap::from([("", BOT_API_COMMIT), ("td", TDLIB_COMMIT)]);
    for folder in pins.keys() {
        let repository = checkout.join(folder);
        if !repository.join(".git").exists() {
            eprintln!(
                "the cited declarations go unchecked: '{}' holds no checkout",
                repository.display()
            );
            return;
        }
    }
    let heads: BTreeMap<_, _> = pins
        .keys()
        .map(|folder| {
            let head = reference::head(&checkout.join(folder))
                .unwrap_or_else(|err| panic!("{}", report(&err)));
            (*folder, head)
        })
        .collect();
    if heads.iter().all(|(folder, head)| head == pins[folder]) {
        return;
    }

    let mut names: BTreeMap<String, Vec<Name>> = BTreeMap::new();
    for file in sources(package).expect("the package's sources") {
        let text = fs::read_to_string(&file).expect("a source file");
        for citation in citations::find(&text) {
            if let Cited::Name(name) = citation.cited {
                let cited = names.entry(citation.path).or_default();
                if !cited.contains(&name) {
                    cited.push(name);
                }
            }
        }
    }

    let mut changed = BTreeSet::new();
    for (path, cited) in names {
        // The first test reports a path that leaves its folder.
        if !citations::stays_in_its_folder(&path) {
            continue;
        }
        let folder = citations::project_folder(&path);
        let repository = checkout.join(folder);
        // A file either side lacks declares nothing.
        let pinned = reference::read_at(&repository, pins[folder], &path)
            .unwrap_or_else(|err| {
                panic!(
                    "{path} at the pins, which the checkout's history needs: {}",
                    report(&err)
                )
            })
            .unwrap_or_default();
        let current = reference::read_at(&repository, &heads[folder], &path)
            .unwrap_or_else(|err| panic!("{}", report(&err)))
            .unwrap_or_default();
        let pinned = Declarations::of(Path::new(&path), &String::from_utf8_lossy(&pinned));
        let current = Declarations::of(Path::new(&path), &String::from_utf8_lossy(&current));
        for name in cited {
            if pinned.code(&name) != current.code(&name) {
                changed.insert(format!("{path}, {name}"));
            }
        }
    }
    assert!(
        changed.is_empty(),
        "the checkout moved from the pins, changing {} cited declarations:\n{}",
        changed.len(),
        changed.into_iter().collect::<Vec<_>>().join("\n")
    );
}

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
