//! Telegram message formatting checker ported from the Bot API server.
//!
//! It tells a Telegram bot, before it sends, what the pinned Bot API server
//! does with a formatted-text field: refuses it, with the error the bot would
//! get, or accepts it, with the text and the entities the bot reads back. It
//! serves the test suites of bots and of the libraries that build their
//! messages, and it sends nothing.
//!
//! # Examples
//!
//! ```
//! use verdigram::{Method, Request, Verdict, check};
//!
//! let verdict = check(&Request::new(Method::SendMessage, b""));
//! let Verdict::Refused(refused) = verdict else {
//!     panic!("the server accepts an empty text");
//! };
//! assert_eq!(refused.error_code(), 400);
//! assert_eq!(refused.description(), "Bad Request: message text is empty");
//! ```
//!
//! # Features
//!
//! - `cli`: the command-line program, with clap, which parses its arguments,
//!   on by default; a library caller turns it off with
//!   `default-features = false`, which leaves clap out of its build.

// Input never panics the library, and an index, a slice, or unchecked
// arithmetic is where it could, so only the tests may use them.
#![cfg_attr(
    not(test),
    warn(clippy::indexing_slicing, clippy::arithmetic_side_effects)
)]

mod check;
mod error;
mod pins;
mod runtime;
mod server;
mod tdlib;
mod tdutils;
#[cfg(test)]
#[path = "../tests/upstream/mod.rs"]
mod upstream;
mod verdict;

pub use check::{Method, PIN, Pin, Request, check};
pub use error::Error;
pub use verdict::{
    Accepted, DependsOn, Entity, EntityKind, Mark, MarkKind, MarkScope, Refused, Verdict,
};

#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;
