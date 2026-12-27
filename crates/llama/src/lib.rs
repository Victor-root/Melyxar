//! The program the models of language run in: llama.cpp's server.
//!
//! It translates subtitles, writes down what is said in a video and says when
//! each word of it is said, each with a model of its own. What is asked of a
//! model and what is made of its answer belongs to whoever asks; here is the
//! program itself: found on the machine, started on a model for the time it is
//! needed, spoken to over a socket nobody else can reach, and let go of.
//!
//! It is a program apart, like the media tools, so what happens to it, a model
//! too big for the memory, a card that lets go, is an error here and not the
//! end of the server.

#![forbid(unsafe_code)]

mod engine;
mod question;

pub use engine::{Card, Engine, Error, Options, Tool, Work};
pub use question::{Question, Said, Sound, rows_in, tokens_in};
