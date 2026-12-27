//! What is said in a recording, and when.
//!
//! Two models share the work. The first writes down what is said in a piece of
//! the recording. The second is handed the same piece with those words and says
//! when each is said. What they are asked, and what is made of their answers,
//! is here: where the recording is cut, what an answer that goes round and
//! round is worth, which language it was all in, and how the moments of a whole
//! sentence are settled together. The models themselves run elsewhere, behind
//! `Models`, which is handed a question and gives back the answer.
//!
//! Each piece is heard on its own. Nothing said before it is whispered to the
//! model: a mistake stays where it was made, and the language may change along
//! the way.
//!
//! Nothing here knows about a video, a database or a job.

#![forbid(unsafe_code)]

mod gguf;
mod language;
mod placing;
mod recording;

use melyxar_llama::{Error, Question, Said, Sound, rows_in, tokens_in};
use melyxar_subtitling::{Word, pieces as words_in, width, without_loops};
use serde_json::json;
use whatlang::Lang;

pub use placing::{Aligner, Voice};
pub use recording::{RATE, Recording};

use language::Tongues;
use placing::Asked;
use recording::Piece;

/// How long a piece may be and still be worth cutting in two when its answer
/// never ends, or has more words than can be placed at once.
const WORTH_CUTTING_MS: u64 = 6_000;

/// The most the model that places words is to read at once, in its own units:
/// half a minute of sound, and what is said in it by somebody in a hurry. It
/// holds more than a megabyte of memory for each of them.
pub const READ_AT_ONCE: u32 = 896;
/// What a second of sound is to that model, in the same units.
const A_SECOND_OF_SOUND: f64 = 12.5;
/// What stands around the sound.
const AROUND_THE_SOUND: usize = 4;

/// The families of models that listen, each asked in its own way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Family {
    /// Cohere Transcribe 2, and its light version.
    Cohere,
    /// Qwen3-ASR.
    Qwen,
}

impl Family {
    /// The languages the family hears.
    pub(crate) fn languages(self) -> &'static [Lang] {
        match self {
            Self::Cohere => &[
                Lang::Ara, Lang::Cmn, Lang::Deu, Lang::Ell, Lang::Eng, Lang::Fra, Lang::Ita, Lang::Jpn, Lang::Kor,
                Lang::Nld, Lang::Pol, Lang::Por, Lang::Spa, Lang::Vie,
            ],
            Self::Qwen => &[
                Lang::Ara, Lang::Ces, Lang::Cmn, Lang::Dan, Lang::Deu, Lang::Ell, Lang::Eng, Lang::Fin, Lang::Fra,
                Lang::Hin, Lang::Hun, Lang::Ind, Lang::Ita, Lang::Jpn, Lang::Kor, Lang::Mkd, Lang::Nld, Lang::Pes,
                Lang::Pol, Lang::Por, Lang::Ron, Lang::Rus, Lang::Spa, Lang::Swe, Lang::Tgl, Lang::Tha, Lang::Tur,
                Lang::Vie,
            ],
        }
    }

    /// A piece of recording to write down.
    fn question(self, piece: &Piece) -> Question {
        let sound = Sound::of(&piece.samples, RATE).part();
        let said = json!({ "role": "user", "content": [sound] });
        // As fast as anybody speaks, in any script, and no further: a model
        // that goes round stops there.
        let longest = 40 + 25 * piece.lasts_ms().div_ceil(1_000) as usize;
        match self {
            // Told to find the language, and to leave out the hesitations.
            Self::Cohere => {
                let told = json!({ "role": "system", "content": "<|clean|><|unklang|>" });
                Question::conversation(&[told, said], longest)
            }
            Self::Qwen => Question::conversation(&[said], longest),
        }
    }
}

/// Whatever answers the questions: the models, or what stands in for them.
pub trait Models {
    type Error: From<std::io::Error>;

    /// The answer of the model that writes down what is said, or nothing when
    /// it could not answer this question and may answer the next.
    fn hear(&mut self, question: &Question) -> impl Future<Output = Result<Option<Vec<u8>>, Self::Error>> + Send;

    /// The answer of the model that says when it is said, likewise.
    fn place(&mut self, question: &Question) -> impl Future<Output = Result<Option<Vec<u8>>, Self::Error>> + Send;
}

/// What came of listening to a recording.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Heard {
    pub words: Vec<Word>,
    /// The language most of it was said in, in two letters, when there was
    /// enough of it to tell.
    pub language: Option<&'static str>,
    /// How many pieces were listened to.
    pub pieces: usize,
    /// How many of them got no answer.
    pub lost: usize,
    /// How many were written down without the moment of their words.
    pub unplaced: usize,
}

/// Listens to a recording to its end.
///
/// `told` is given how far along it is, from nought to one, after each piece.
pub async fn listen<M: Models>(
    recording: &mut Recording,
    voice: Voice,
    family: Family,
    aligner: &Aligner,
    models: &mut M,
    mut told: impl FnMut(f64),
) -> Result<Heard, M::Error> {
    let mut heard = Heard { words: Vec::new(), language: None, pieces: 0, lost: 0, unplaced: 0 };
    let mut tongues = Tongues::among(family.languages());
    let whole = recording.lasts_ms().max(1);
    while let Some(piece) = recording.next().await? {
        let ends_at = piece.from_ms + piece.lasts_ms();
        if !piece.is_silent() {
            let mut to_hear = vec![piece];
            while let Some(piece) = to_hear.pop() {
                let Some(said) = written_down(models, family, &piece).await? else {
                    heard.pieces += 1;
                    heard.lost += 1;
                    continue;
                };
                let can_be_cut = piece.lasts_ms() >= WORTH_CUTTING_MS;
                let words = words_of(&said.text);
                // An answer that has no end is the model going round. Half of
                // the piece at a time, it finds its way more often than not.
                let found = match said.cut_short && can_be_cut {
                    true => Found::TooMuch,
                    false if words.is_empty() => Found::Moments(Vec::new()),
                    false => moments_of(models, aligner, voice, &piece, &words).await?,
                };
                let moments = match found {
                    Found::Moments(moments) => moments,
                    Found::TooMuch if can_be_cut => {
                        tracing::debug!(from_ms = piece.from_ms, "listening: a piece is too much at once, so it is cut in two");
                        let (first, second) = piece.halves();
                        to_hear.extend([second, first]);
                        continue;
                    }
                    Found::TooMuch | Found::Nothing => {
                        heard.unplaced += 1;
                        evenly(&piece, &words)
                    }
                };
                heard.pieces += 1;
                tongues.hear(&said.text);
                heard.words.extend(
                    words.into_iter().zip(moments).map(|(text, (from_ms, to_ms))| Word { text, from_ms, to_ms }),
                );
            }
        }
        told(ends_at as f64 / whole as f64);
    }
    heard.words = without_loops(heard.words);
    heard.language = tongues.most_heard();
    Ok(heard)
}

async fn written_down<M: Models>(models: &mut M, family: Family, piece: &Piece) -> Result<Option<Said>, M::Error> {
    let answer = models.hear(&family.question(piece)).await?;
    Ok(answer.and_then(|answer| understood(Said::read(&answer))))
}

/// The words of an answer, without what a model repeats when it goes round.
fn words_of(text: &str) -> Vec<String> {
    // A dash with no space around it holds two words together that are not one.
    let words = words_in(&text.replace('\u{2014}', " \u{2014} "));
    let without_time = words.into_iter().map(|text| Word { text, from_ms: 0, to_ms: 0 }).collect();
    let words: Vec<String> = without_loops(without_time).into_iter().map(|word| word.text).collect();
    match words.iter().any(|word| word.chars().any(char::is_alphanumeric)) {
        true => words,
        false => Vec::new(),
    }
}

/// What came of asking when the words of a piece are said.
enum Found {
    /// The start and the end of each.
    Moments(Vec<(u64, u64)>),
    /// There are more words than can be placed at once.
    TooMuch,
    /// No answer that can be used.
    Nothing,
}

async fn moments_of<M: Models>(
    models: &mut M,
    aligner: &Aligner,
    voice: Voice,
    piece: &Piece,
    words: &[String],
) -> Result<Found, M::Error> {
    let Some(asked) = Asked::about(words) else {
        return Ok(Found::Nothing);
    };
    let Some(tokens) = models.place(&Question::tokens_of(&asked.text)).await? else {
        return Ok(Found::Nothing);
    };
    let Some(tokens) = understood(tokens_in(&tokens)) else {
        return Ok(Found::Nothing);
    };
    let sound = (piece.lasts_ms() as f64 / 1_000.0 * A_SECOND_OF_SOUND).ceil() as usize + AROUND_THE_SOUND;
    if sound + tokens.len() > READ_AT_ONCE as usize {
        return Ok(Found::TooMuch);
    }
    let sound = Sound::of(&piece.samples, RATE);
    let Some(rows) = models.place(&Question::reading(&sound, &asked.text)).await? else {
        return Ok(Found::Nothing);
    };
    let moments = understood(rows_in(&rows)).and_then(|rows| aligner.place(voice, piece, words, &asked, &tokens, &rows));
    Ok(moments.map_or(Found::Nothing, Found::Moments))
}

/// An answer that can be read, or nothing and a word about it.
fn understood<T>(answer: Result<T, Error>) -> Option<T> {
    answer.inspect_err(|error| tracing::debug!(%error, "listening: an answer makes no sense")).ok()
}

/// The time of a piece shared among its words, each taking what its letters
/// do: wrong by a second here and there, and better than nothing.
fn evenly(piece: &Piece, words: &[String]) -> Vec<(u64, u64)> {
    let whole = words.iter().map(|word| width(word) as u64 + 1).sum::<u64>().max(1);
    let mut before = 0;
    let at = |before: u64| piece.from_ms + piece.lasts_ms() * before / whole;
    words
        .iter()
        .map(|word| {
            let from = at(before);
            before += width(word) as u64 + 1;
            (from, at(before))
        })
        .collect()
}

#[cfg(test)]
mod tests;
