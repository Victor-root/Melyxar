//! Making lines of subtitle a viewer can read.
//!
//! Two things in Melyxar write subtitles nobody typed: the listening, which
//! gives words with the moment each is said, and the translation, which gives
//! back sentences in another language. Both have to become lines somebody can
//! read while watching: short enough for two rows, on the screen when they are
//! said, long enough to be read, cut where a person would cut them.
//!
//! All of that is arithmetic on text and time, so it lives here on its own.
//! Nothing here reads a file, launches anything or knows a language model:
//! words or cues in, cues out. Nothing here depends on another crate of
//! Melyxar either.

#![forbid(unsafe_code)]

mod cues;
mod rows;
mod sentences;
mod spread;
mod subrip;
mod text;
mod words;

pub use cues::cues_of;
pub use sentences::{ends_a_sentence, is_sung, sentences_of};
pub use spread::spread;
pub use subrip::{parse, render};
pub use text::{pieces, set_in_french, width};
pub use words::{Word, without_loops};

/// The most one row of a subtitle holds, in ordinary letters: what a
/// television and a phone both show without breaking it again.
pub const ROW: usize = 42;

/// The most one cue holds: two rows.
pub const LONGEST_CUE: usize = 2 * ROW;

/// One line of subtitle: when it is shown, and what it says. The text has no
/// line break in it: how it falls on two rows is decided when it is written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cue {
    pub from_ms: u64,
    pub to_ms: u64,
    pub text: String,
}
