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

pub use error::Error;

#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;
