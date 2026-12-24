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
use crate::support::entities::Entities;
use crate::support::errors::report;
use crate::support::fields::without_each_piece;
use crate::support::reference::{self, Reference};

// The seeds every run draws from, unless the weekly run names a fresh one.
const SEEDS: [u64; 2] = [20_261_221, 20_261_222];

/// The most bytes of requests one round of shrinking hands the reference.
const ROUND_BYTES: usize = 16 << 20;

const SHOWN_BYTES: usize = 500;

const SHOWN_CHARACTERS: usize = 200;

#[derive(Clone)]
struct Drawn {
    field: Vec<u8>,
    entities: Entities,
}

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

/// Holds `check` to the pinned server on each field with its entities, failing
/// with the smallest request found that still differs.
fn compare(name: &str, fields: Vec<Vec<u8>>, entities: Vec<Entities>, seed: u64) {
    let method: Method = name
        .parse()
        .unwrap_or_else(|err| panic!("{name}: {}", report(&err)));
    let reference = Reference::build().unwrap_or_else(|err| panic!("{}", report(&err)));
    let drawn: Vec<Drawn> = fields
        .into_iter()
        .zip(entities)
        .map(|(field, entities)| Drawn { field, entities })
        .collect();
    let answers = answer(&reference, name, &drawn)
        .unwrap_or_else(|err| panic!("seed {seed}: {}", report(&err)));

    let Some(index) = drawn
        .iter()
        .zip(&answers)
        .position(|(drawn, theirs)| !agrees(&our_answer(method, drawn), theirs))
    else {
        return;
    };
    // Numbered from 1, as the reference numbers its requests.
    let number = index + 1;
    let smallest = shrink(&reference, name, method, drawn[index].clone())
        .unwrap_or_else(|err| panic!("seed {seed}, request {number}: {}", report(&err)));
    let ours = our_answer(method, &smallest).map_or_else(|panic| panic, |ours| ours.excerpt());
    let theirs = match answer(&reference, name, slice::from_ref(&smallest)) {
        Ok(mut answers) => match answers.pop() {
            Some(Ok(theirs)) => theirs.excerpt(),
            Some(Err(err)) => format!("a line the test cannot read, as {err}"),
            None => "no answer".to_owned(),
        },
        Err(err) => report(&err),
    };
    panic!(
        "check differs on seed {seed}, request {number}, shrunk to the field {} and the \
         entities {}: the project gives {ours}, the pinned server {theirs}",
        shown(&smallest.field),
        shown(&smallest.entities.bytes())
    );
}

fn answer(
    reference: &Reference,
    name: &str,
    drawn: &[Drawn],
) -> Result<Vec<Result<Answer, LineError>>, reference::Error> {
    let folder = tempfile::tempdir().expect("a temporary folder");
    let entities: Vec<Vec<u8>> = drawn.iter().map(|drawn| drawn.entities.bytes()).collect();
    let requests: Vec<reference::Request<'_>> = drawn
        .iter()
        .zip(&entities)
        .map(|(drawn, entities)| reference::Request {
            method: name,
            field: &drawn.field,
            entities,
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
fn our_answer(method: Method, drawn: &Drawn) -> Result<Answer, String> {
    let entities = drawn.entities.bytes();
    panic::catch_unwind(|| {
        Answer::of_verdict(&check(
            &Request::new(method, &drawn.field).entities(&entities),
        ))
    })
    .map_err(|payload| {
        let message = payload
            .downcast_ref::<&str>()
            .map(|message| (*message).to_owned())
            .or_else(|| payload.downcast_ref::<String>().cloned())
            .unwrap_or_default();
        let shown: String = message.chars().take(SHOWN_CHARACTERS).collect();
        format!("a panic, {shown:?}")
    })
}

fn agrees(ours: &Result<Answer, String>, theirs: &Result<Answer, LineError>) -> bool {
    matches!((ours, theirs), (Ok(ours), Ok(theirs)) if ours == theirs)
}

fn shrink(
    reference: &Reference,
    name: &str,
    method: Method,
    mut drawn: Drawn,
) -> Result<Drawn, reference::Error> {
    if let Entities::Array { members, space } = &drawn.entities {
        let (field, space) = (drawn.field.clone(), *space);
        drawn = smallest(reference, name, method, members.clone(), |members| Drawn {
            field: field.clone(),
            entities: Entities::Array {
                members: members.to_vec(),
                space,
            },
        })?;
    }
    let entities = drawn.entities.clone();
    smallest(reference, name, method, drawn.field, |field| Drawn {
        field: field.to_vec(),
        entities: entities.clone(),
    })
}

/// Returns the smallest request found that `rebuild` makes of `items` and that
/// still differs.
fn smallest<T: Clone>(
    reference: &Reference,
    name: &str,
    method: Method,
    mut items: Vec<T>,
    rebuild: impl Fn(&[T]) -> Drawn,
) -> Result<Drawn, reference::Error> {
    let mut pieces = 2;
    loop {
        let current = rebuild(&items);
        let bytes = current.field.len() + current.entities.bytes().len();
        let most = (ROUND_BYTES / bytes.max(1)).min(items.len());
        if pieces > most {
            return Ok(current);
        }
        let mut candidates = without_each_piece(&items, pieces);
        let requests: Vec<Drawn> = candidates.iter().map(|items| rebuild(items)).collect();
        let answers = answer(reference, name, &requests)?;
        let smaller = requests
            .iter()
            .zip(&answers)
            .position(|(request, theirs)| !agrees(&our_answer(method, request), theirs));
        match smaller {
            Some(index) => {
                items = candidates.swap_remove(index);
                pieces = (pieces - 1).max(2);
            }
            None if pieces < most => pieces = (pieces * 2).min(most),
            None => return Ok(current),
        }
    }
}

fn shown(bytes: &[u8]) -> String {
    match bytes.get(..SHOWN_BYTES) {
        Some(start) if start.len() < bytes.len() => {
            format!("b\"{}…\" of {} bytes", start.escape_ascii(), bytes.len())
        }
        _ => format!("b\"{}\"", bytes.escape_ascii()),
    }
}
