use std::path::Path;

use crate::support::corpus;
use crate::support::errors::report;
use crate::support::reference::{Reference, Request};

#[test]
#[ignore = "runs the pinned telegram-bot-api"]
fn each_line_the_corpus_records_is_the_references_answer() {
    let package = Path::new(env!("CARGO_MANIFEST_DIR"));
    let cases = corpus::read(package).unwrap_or_else(|err| panic!("{}", report(&err)));
    assert!(!cases.is_empty(), "the corpus holds no case");
    let reference = Reference::build().unwrap_or_else(|err| panic!("{}", report(&err)));
    let folder = tempfile::tempdir().expect("a temporary folder");
    let requests: Vec<Request<'_>> = cases
        .iter()
        .map(|case| Request {
            method: &case.method,
            field: &case.field,
            parse_mode: &case.parse_mode,
            entities: &case.entities,
        })
        .collect();

    let answers = reference
        .answer(folder.path(), &requests)
        .unwrap_or_else(|err| panic!("{}", report(&err)));

    let differing: Vec<String> = cases
        .iter()
        .zip(&answers)
        .filter(|(case, answer)| case.verdict.strip_suffix(b"\n") != Some(answer.as_bytes()))
        .map(|(case, answer)| {
            format!(
                "{}\n  recorded:  {}\n  reference: {answer}",
                case.name,
                String::from_utf8_lossy(&case.verdict).trim_end()
            )
        })
        .collect();
    assert!(
        differing.is_empty(),
        "the reference answers {} of {} cases with other lines:\n{}",
        differing.len(),
        cases.len(),
        differing.join("\n")
    );
}
