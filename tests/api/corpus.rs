use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use verdigram::{Method, Request, check};

use crate::support::answers::Answer;
use crate::support::corpus::{self, Case};
use crate::support::errors::report;
use crate::{CAPTION_EDITS_AND_COPY, MEDIA_SENDS, TEXT_EDITS};

type Inputs<'a> = BTreeMap<&'a str, (&'a [u8], &'a [u8], &'a [u8])>;

fn inputs<'a>(cases: &'a [Case], method: &str) -> Inputs<'a> {
    cases
        .iter()
        .filter(|case| case.method == method)
        .map(|case| {
            let stem = case
                .name
                .split_once('/')
                .map_or(case.name.as_str(), |(_, stem)| stem);
            (
                stem,
                (
                    case.field.as_slice(),
                    case.parse_mode.as_slice(),
                    case.entities.as_slice(),
                ),
            )
        })
        .collect()
}

#[test]
fn check_gives_each_case_of_the_corpus_the_verdict_the_reference_recorded() {
    let package = Path::new(env!("CARGO_MANIFEST_DIR"));
    let cases = corpus::read(package).unwrap_or_else(|err| panic!("{}", report(&err)));
    assert!(!cases.is_empty(), "the corpus holds no case");

    let mut differing = Vec::new();
    for case in &cases {
        let method: Method = case
            .method
            .parse()
            .unwrap_or_else(|err| panic!("{}: {}", case.name, report(&err)));
        let line = case
            .verdict
            .strip_suffix(b"\n")
            .unwrap_or_else(|| panic!("{}: the line ends without a line feed", case.name));
        let recorded = Answer::of_line(line).unwrap_or_else(|err| panic!("{}: {err}", case.name));
        let given = Answer::of_verdict(&check(
            &Request::new(method, &case.field)
                .parse_mode(&case.parse_mode)
                .entities(&case.entities),
        ));
        if given != recorded {
            differing.push(format!(
                "{}: check gives {}, the reference {}",
                case.name,
                given.excerpt(),
                recorded.excerpt()
            ));
        }
    }
    assert!(
        differing.is_empty(),
        "{} of {} cases differ:\n{}",
        differing.len(),
        cases.len(),
        differing.join("\n")
    );
}

#[test]
fn each_text_edits_and_each_captions_folder_holds_the_same_cases() {
    let package = Path::new(env!("CARGO_MANIFEST_DIR"));
    let cases = corpus::read(package).unwrap_or_else(|err| panic!("{}", report(&err)));
    let captions: Vec<&str> = MEDIA_SENDS
        .into_iter()
        .chain(CAPTION_EDITS_AND_COPY)
        .collect();
    for methods in [TEXT_EDITS.as_slice(), captions.as_slice()] {
        let [first, others @ ..] = methods else {
            panic!("a group without methods");
        };
        let expected = inputs(&cases, first);
        assert!(!expected.is_empty(), "{first} holds no case");

        for method in others {
            let given = inputs(&cases, method);
            let differing: BTreeSet<&str> = expected
                .keys()
                .chain(given.keys())
                .copied()
                .filter(|stem| expected.get(stem) != given.get(stem))
                .collect();
            assert!(
                differing.is_empty(),
                "{method} differs from {first} in {differing:?}"
            );
        }
    }
}
