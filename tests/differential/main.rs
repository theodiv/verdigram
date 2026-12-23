//! The project compared with each program it reproduces, on the same input.

#[path = "../support/mod.rs"]
mod support;

mod check;
mod corpus;

use std::env;
use std::panic;
use std::slice;

use verdigram::{Method, Request, check};

use crate::support::answers::{Answer, LineError};
use crate::support::errors::report;
use crate::support::fields::without_each_piece;
use crate::support::reference::{self, Reference};

// The seeds every run draws from, unless the weekly run names a fresh one.
const SEEDS: [u64; 2] = [20_261_221, 20_261_222];

/// The most bytes of fields one round of shrinking hands the reference.
const ROUND_BYTES: usize = 16 << 20;

const SHOWN_BYTES: usize = 500;

const SHOWN_CHARACTERS: usize = 200;

fn seeds() -> Vec<u64> {
    env::var("DIFFERENTIAL_SEED").map_or_else(
        |_| SEEDS.to_vec(),
        |seed| vec![seed.parse().expect("DIFFERENTIAL_SEED holds a number")],
    )
}

fn count() -> usize {
    env::var("DIFFERENTIAL_COUNT").map_or(10_000, |count| {
        count.parse().expect("DIFFERENTIAL_COUNT holds a number")
    })
}

/// Holds `check` to the pinned server on each of `fields`, failing with the
/// smallest field found that still differs.
fn compare(name: &str, fields: &[Vec<u8>], seed: u64) {
    let method: Method = name
        .parse()
        .unwrap_or_else(|err| panic!("{name}: {}", report(&err)));
    let reference = Reference::build().unwrap_or_else(|err| panic!("{}", report(&err)));
    let answers = answer(&reference, name, fields)
        .unwrap_or_else(|err| panic!("seed {seed}: {}", report(&err)));

    let Some(index) = fields
        .iter()
        .zip(&answers)
        .position(|(field, theirs)| !agrees(&our_answer(method, field), theirs))
    else {
        return;
    };
    // Numbered from 1, as the reference numbers its requests.
    let number = index + 1;
    let field = shrink(&reference, name, method, fields[index].clone())
        .unwrap_or_else(|err| panic!("seed {seed}, field {number}: {}", report(&err)));
    let ours = our_answer(method, &field).map_or_else(|panic| panic, |ours| ours.excerpt());
    let theirs = match answer(&reference, name, slice::from_ref(&field)) {
        Ok(mut answers) => match answers.pop() {
            Some(Ok(theirs)) => theirs.excerpt(),
            Some(Err(err)) => format!("a line the test cannot read, as {err}"),
            None => "no answer".to_owned(),
        },
        Err(err) => report(&err),
    };
    panic!(
        "check differs on seed {seed}, field {number}, shrunk to {}: the project gives {ours}, \
         the pinned server {theirs}",
        shown(&field)
    );
}

fn answer(
    reference: &Reference,
    name: &str,
    fields: &[Vec<u8>],
) -> Result<Vec<Result<Answer, LineError>>, reference::Error> {
    let folder = tempfile::tempdir().expect("a temporary folder");
    let requests: Vec<reference::Request<'_>> = fields
        .iter()
        .map(|field| reference::Request {
            method: name,
            field,
            entities: b"",
        })
        .collect();
    let lines = reference.answer(folder.path(), &requests)?;
    Ok(lines
        .iter()
        .map(|line| Answer::of_line(line.as_bytes()))
        .collect())
}

/// Returns `check`'s answer, or the panic it raises, so a panic shrinks and
/// fails as a difference does.
fn our_answer(method: Method, field: &[u8]) -> Result<Answer, String> {
    panic::catch_unwind(|| Answer::of_verdict(&check(&Request::new(method, field)))).map_err(
        |payload| {
            let message = payload
                .downcast_ref::<&str>()
                .map(|message| (*message).to_owned())
                .or_else(|| payload.downcast_ref::<String>().cloned())
                .unwrap_or_default();
            let shown: String = message.chars().take(SHOWN_CHARACTERS).collect();
            format!("a panic, {shown:?}")
        },
    )
}

fn agrees(ours: &Result<Answer, String>, theirs: &Result<Answer, LineError>) -> bool {
    matches!((ours, theirs), (Ok(ours), Ok(theirs)) if ours == theirs)
}

fn shrink(
    reference: &Reference,
    name: &str,
    method: Method,
    mut field: Vec<u8>,
) -> Result<Vec<u8>, reference::Error> {
    let mut pieces = 2;
    loop {
        let most = (ROUND_BYTES / field.len().max(1)).min(field.len());
        if pieces > most {
            return Ok(field);
        }
        let candidates = without_each_piece(&field, pieces);
        let answers = answer(reference, name, &candidates)?;
        let smaller = candidates
            .into_iter()
            .zip(&answers)
            .find(|(candidate, theirs)| !agrees(&our_answer(method, candidate), theirs));
        match smaller {
            Some((smaller, _)) => {
                field = smaller;
                pieces = (pieces - 1).max(2);
            }
            None if pieces < most => pieces = (pieces * 2).min(most),
            None => return Ok(field),
        }
    }
}

fn shown(field: &[u8]) -> String {
    match field.get(..SHOWN_BYTES) {
        Some(start) if start.len() < field.len() => {
            format!("b\"{}…\" of {} bytes", start.escape_ascii(), field.len())
        }
        _ => format!("b\"{}\"", field.escape_ascii()),
    }
}
