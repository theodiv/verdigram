//! Telegram message formatting checker ported from the Bot API server.
//!
//! # Features
//!
//! - `cli`: the command-line program, on by default; a library caller turns
//!   it off with `default-features = false`.

// Input never panics the library, and an index, a slice, or unchecked
// arithmetic is where it could, so only the tests may use them.
#![cfg_attr(
    not(test),
    warn(clippy::indexing_slicing, clippy::arithmetic_side_effects)
)]

mod error;
#[expect(dead_code, reason = "no code reads the pins yet, which the ports cite")]
mod pins;
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "no port that reads through it has a caller outside the tests yet"
    )
)]
mod runtime;
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "the port has no caller outside the tests yet")
)]
mod tdlib;
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "the port has no caller outside the tests yet")
)]
mod tdutils;
#[cfg(test)]
#[path = "../tests/upstream/mod.rs"]
mod upstream;

pub use error::Error;

#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;
