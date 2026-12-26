use std::path::Path;

use verdigram::{Method, Request, check};

use crate::support::answers::Answer;
use crate::support::corpus;
use crate::support::errors::report;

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
