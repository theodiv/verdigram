//! The project compared with each program it reproduces, on the same input.

#[path = "../support/mod.rs"]
mod support;

mod check;
mod corpus;

use std::env;
use std::panic;
use std::slice;

use verdigram::{MarkKind, Method, Request, Verdict, check};

use crate::support::answers::{Answer, LineError};
use crate::support::entities::Entities;
use crate::support::errors::report;
use crate::support::fields::without_each_piece;
use crate::support::reference::{self, Reference};

// The seeds every run draws from, unless the weekly run names a fresh one.
const SEEDS: [u64; 2] = [20_261_221, 20_261_222];

const ROUND_BYTES: usize = 16 << 20;

const SHOWN_BYTES: usize = 500;

const SHOWN_CHARACTERS: usize = 200;

const IN_ORDER_MAX: usize = 16;

#[derive(Clone)]
struct Drawn {
    method: &'static str,
    field: Vec<u8>,
    parse_mode: Vec<u8>,
    entities: Entities,
}

struct Ours {
    answer: Answer,
    entity_order: bool,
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

fn compare(drawn: Vec<Drawn>, seed: u64) {
    let reference = Reference::build().unwrap_or_else(|err| panic!("{}", report(&err)));
    let answers =
        answer(&reference, &drawn).unwrap_or_else(|err| panic!("seed {seed}: {}", report(&err)));

    let Some(index) = drawn
        .iter()
        .zip(&answers)
        .position(|(drawn, theirs)| !agrees(&our_answer(drawn), theirs, drawn))
    else {
        return;
    };
    // Numbered from 1, as the reference numbers its requests.
    let number = index + 1;
    let smallest = shrink(&reference, drawn[index].clone())
        .unwrap_or_else(|err| panic!("seed {seed}, request {number}: {}", report(&err)));
    let ours = our_answer(&smallest).map_or_else(|panic| panic, |ours| ours.answer.excerpt());
    let theirs = match answer(&reference, slice::from_ref(&smallest)) {
        Ok(mut answers) => match answers.pop() {
            Some(Ok(theirs)) => theirs.excerpt(),
            Some(Err(err)) => format!("a line the test cannot read, as {err}"),
            None => "no answer".to_owned(),
        },
        Err(err) => report(&err),
    };
    panic!(
        "check differs on seed {seed}, request {number}, shrunk to {} with the field {}, the \
         parse mode {}, and the entities {}: the project gives {ours}, the pinned server \
         {theirs}",
        smallest.method,
        shown(&smallest.field),
        shown(&smallest.parse_mode),
        shown(&smallest.entities.bytes())
    );
}

fn answer(
    reference: &Reference,
    drawn: &[Drawn],
) -> Result<Vec<Result<Answer, LineError>>, reference::Error> {
    let folder = tempfile::tempdir().expect("a temporary folder");
    let entities: Vec<Vec<u8>> = drawn.iter().map(|drawn| drawn.entities.bytes()).collect();
    let requests: Vec<reference::Request<'_>> = drawn
        .iter()
        .zip(&entities)
        .map(|(drawn, entities)| reference::Request {
            method: drawn.method,
            field: &drawn.field,
            parse_mode: &drawn.parse_mode,
            entities,
        })
        .collect();
    let lines = reference.answer(folder.path(), &requests)?;
    Ok(lines
        .iter()
        .map(|line| Answer::of_line(line.as_bytes()))
        .collect())
}

fn our_answer(drawn: &Drawn) -> Result<Ours, String> {
    let method: Method = drawn
        .method
        .parse()
        .unwrap_or_else(|err| panic!("{}: {}", drawn.method, report(&err)));
    let entities = drawn.entities.bytes();
    // A panic shrinks and fails as a difference does.
    panic::catch_unwind(|| {
        let verdict = check(
            &Request::new(method, &drawn.field)
                .parse_mode(&drawn.parse_mode)
                .entities(&entities),
        );
        let marks = match &verdict {
            Verdict::Accepted(accepted) => accepted.marks(),
            Verdict::Refused(refused) => refused.marks(),
        };
        Ours {
            answer: Answer::of_verdict(&verdict),
            entity_order: marks
                .iter()
                .any(|mark| mark.kind() == MarkKind::EntityOrder),
        }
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

fn agrees(ours: &Result<Ours, String>, theirs: &Result<Answer, LineError>, drawn: &Drawn) -> bool {
    match (ours, theirs) {
        (Ok(ours), Ok(theirs)) if ours.answer == *theirs => true,
        // The reference's sort may keep another of the entities that tie.
        (Ok(ours), Ok(theirs)) => {
            ours.entity_order
                && entity_count(drawn) > IN_ORDER_MAX
                && matches!(ours.answer, Answer::Accepted { .. })
                && matches!(theirs, Answer::Accepted { .. })
        }
        _ => false,
    }
}

// The most entities a sort can hold: those the request lists, or with a parse
// mode and a field to parse, those its markup can open, which the server reads
// in their place (telegram-bot-api/Client.cpp, Client::get_formatted_text()).
fn entity_count(drawn: &Drawn) -> usize {
    let parse_mode = if drawn.field.is_empty() {
        Vec::new()
    } else {
        drawn.parse_mode.to_ascii_lowercase()
    };
    match parse_mode.as_slice() {
        b"html" => html_openers(&drawn.field),
        b"markdownv2" => markdown_v2_openers(&drawn.field),
        b"markdown" => markdown_openers(&drawn.field),
        _ => match &drawn.entities {
            Entities::Array { members, .. } => members.len(),
            Entities::Value(_) => 0,
        },
    }
}

// Each entity opens with a start tag
// (td/telegram/MessageEntity.cpp, parse_html()).
fn html_openers(field: &[u8]) -> usize {
    let mut count = 0;
    let mut bytes = field.iter().peekable();
    while let Some(&byte) = bytes.next() {
        if byte == b'<' && bytes.peek() != Some(&&b'/') {
            count += 1;
        }
    }
    count
}

// A markup that parses gives each entity two of its paired characters, or one
// bracket or quote mark, and an escaped character none
// (td/telegram/MessageEntity.cpp, parse_markdown_v2()).
fn markdown_v2_openers(field: &[u8]) -> usize {
    let (mut paired, mut single) = (0, 0);
    let mut bytes = field.iter().peekable();
    while let Some(&byte) = bytes.next() {
        match byte {
            b'\\' if bytes.peek().is_some_and(|&&next| (1..=126).contains(&next)) => {
                bytes.next();
            }
            b'*' | b'_' | b'~' | b'|' | b'`' => paired += 1,
            b'[' | b'>' => single += 1,
            _ => {}
        }
    }
    paired / 2 + single
}

// As in MarkdownV2, but an entity's text takes no escape, so each character
// counts (td/telegram/MessageEntity.cpp, parse_markdown()).
fn markdown_openers(field: &[u8]) -> usize {
    let paired = field.iter().filter(|byte| b"*_`".contains(byte)).count();
    let single = field.iter().filter(|&&byte| byte == b'[').count();
    paired / 2 + single
}

fn shrink(reference: &Reference, mut drawn: Drawn) -> Result<Drawn, reference::Error> {
    let method = drawn.method;
    if let Entities::Array { members, space } = &drawn.entities {
        let (field, parse_mode, space) = (drawn.field.clone(), drawn.parse_mode.clone(), *space);
        drawn = smallest(reference, members.clone(), |members| Drawn {
            method,
            field: field.clone(),
            parse_mode: parse_mode.clone(),
            entities: Entities::Array {
                members: members.to_vec(),
                space,
            },
        })?;
    }
    let (parse_mode, entities) = (drawn.parse_mode.clone(), drawn.entities.clone());
    smallest(reference, drawn.field, |field| Drawn {
        method,
        field: field.to_vec(),
        parse_mode: parse_mode.clone(),
        entities: entities.clone(),
    })
}

fn smallest<T: Clone>(
    reference: &Reference,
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
        let answers = answer(reference, &requests)?;
        let smaller = requests
            .iter()
            .zip(&answers)
            .position(|(request, theirs)| !agrees(&our_answer(request), theirs, request));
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
