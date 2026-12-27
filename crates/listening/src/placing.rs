//! When each word of a piece is said.
//!
//! The model is given the sound and the words, and for the start and the end of
//! each word it says what it believes of every moment of the piece, twelve and
//! a half to the second. Its likeliest moment is the right one most of the
//! time, and quite wrong at others: the first word after a silence is placed at
//! the start of the silence, a name repeated is placed on the wrong one. So the
//! moments are not taken one at a time. What is kept is the likeliest whole:
//! words in the order they are said, none longer than a word can be, those of a
//! sentence close to one another, and none where there is nothing to be heard.

use std::path::Path;

use crate::gguf::{Table, first_rows};
use crate::recording::{Piece, RATE, loudness};

/// How far apart the moments the model tells apart are.
const STEP_MS: u64 = 80;
/// How many of them the longest piece holds.
const MOMENTS: usize = (30_000 / STEP_MS) as usize + 1;
/// The table that turns what the model makes of a mark into moments.
const LAST_TABLE: &str = "output.weight";
/// What asks the model for a moment, laid twice after each word: when it
/// starts and when it ends.
const MARK: &str = "<timestamp>";

/// How little a moment can be believed in, whatever the model says of it. One
/// that is wrong is sure of itself, and this is what lets the others say so.
const FLOOR: f32 = -4.0;
/// What a word that takes no time costs.
const NO_TIME: f32 = 0.5;
/// The most a silence in the middle of a sentence costs: people do stop to
/// think.
const APART_AT_MOST: f32 = 7.0;
/// What is taken for a hesitation, in seconds.
const HESITATION: f32 = 0.4;
/// How much of that a comma leaves.
const AFTER_A_COMMA: f32 = 0.3;
/// What a moment of a word costs where there is nothing to be heard.
const IN_SILENCE: f32 = 2.0;
/// How far below the loudest of a piece nothing is said any more, in decibels.
const NOTHING_BELOW: f64 = 30.0;

/// How the words of a recording follow one another.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Voice {
    Speaking,
    /// Where a word may be held for seconds, and the next one wait for its bar.
    Singing,
}

impl Voice {
    /// The longest a word may last, in moments: two seconds, or six.
    fn longest_word(self) -> usize {
        match self {
            Self::Speaking => 25,
            Self::Singing => 75,
        }
    }

    /// What each second a word lasts beyond what its letters take costs.
    fn too_long(self) -> f32 {
        match self {
            Self::Speaking => 10.0,
            Self::Singing => 1.0,
        }
    }

    /// What each second of silence in the middle of a sentence costs, beyond a
    /// hesitation.
    fn apart(self) -> f32 {
        match self {
            Self::Speaking => 4.0,
            Self::Singing => 1.0,
        }
    }
}

/// The part of the placing that is a multiplication, done here: the last table
/// of the model, for the moments a piece can hold.
#[derive(Debug, Clone)]
pub struct Aligner {
    moments: Table,
}

/// Words, and what the model is asked about them.
pub(crate) struct Asked {
    /// The words followed by their marks.
    pub(crate) text: String,
    /// Which of the words are in it: those with something to pronounce.
    words: Vec<usize>,
}

impl Asked {
    pub(crate) fn about(words: &[String]) -> Option<Self> {
        let mut asked = Self { text: String::new(), words: Vec::with_capacity(words.len()) };
        for (at, word) in words.iter().enumerate() {
            let said = pronounced(word);
            if !said.is_empty() {
                asked.text.push_str(&said);
                asked.text.push_str(MARK);
                asked.text.push_str(MARK);
                asked.words.push(at);
            }
        }
        (!asked.words.is_empty()).then_some(asked)
    }
}

impl Aligner {
    /// Reads it out of the file of the model.
    pub fn load(model: &Path) -> std::io::Result<Self> {
        Ok(Self { moments: first_rows(model, LAST_TABLE, MOMENTS)? })
    }

    /// When each word is said, in milliseconds of the recording, from what the
    /// model made of each unit of the text it was asked about. Nothing when the
    /// answer is not one to that question.
    pub(crate) fn place(
        &self,
        voice: Voice,
        piece: &Piece,
        words: &[String],
        asked: &Asked,
        tokens: &[u32],
        rows: &[Vec<f32>],
    ) -> Option<Vec<(u64, u64)>> {
        // The text ends on a mark, which is how the model's own number for it
        // is known; and what it makes of the text comes last in its answer.
        let mark = tokens.last()?;
        let before = rows.len().checked_sub(tokens.len())?;
        let marks: Vec<&Vec<f32>> =
            tokens.iter().zip(&rows[before..]).filter(|(token, _)| *token == mark).map(|(_, row)| row).collect();
        if marks.len() != 2 * asked.words.len() || marks.iter().any(|row| row.len() != self.moments.width) {
            return None;
        }
        let moments = (piece.lasts_ms().div_ceil(STEP_MS) as usize + 1).min(self.moments.rows().len());
        let beliefs: Vec<Vec<f32>> = marks.iter().map(|row| self.belief(row, moments)).collect();
        let said: Vec<&str> = asked.words.iter().map(|at| words[*at].as_str()).collect();
        let kept = likeliest(voice, &beliefs, &said, &nothing_to_hear(piece, moments));

        let in_recording = |moment: usize| piece.from_ms + moment as u64 * STEP_MS;
        let mut kept = kept.into_iter();
        let mut last = piece.from_ms;
        let mut placed = Vec::with_capacity(words.len());
        for at in 0..words.len() {
            // A word with nothing to pronounce comes with the one before it.
            let (from, to) = match asked.words.binary_search(&at) {
                Ok(_) => kept.next().map(|(from, to)| (in_recording(from), in_recording(to)))?,
                Err(_) => (last, last),
            };
            last = to;
            placed.push((from, to));
        }
        Some(placed)
    }

    /// How much the model believes in each of the first moments, as logarithms.
    fn belief(&self, row: &[f32], moments: usize) -> Vec<f32> {
        let mut found: Vec<f32> =
            self.moments.rows().take(moments).map(|moment| moment.iter().zip(row).map(|(a, b)| a * b).sum()).collect();
        let most = found.iter().copied().fold(f32::MIN, f32::max);
        let whole = found.iter().map(|belief| (belief - most).exp()).sum::<f32>().ln() + most;
        found.iter_mut().for_each(|belief| *belief -= whole);
        found
    }
}

/// A word as the model takes one: its letters and its figures.
///
/// It was taught Greek neither written nor spoken, and finds its way in it as
/// soon as the letters are ones it can pronounce.
fn pronounced(word: &str) -> String {
    let mut said = String::with_capacity(word.len());
    for character in word.chars() {
        match in_latin(character) {
            Some(letters) => said.push_str(letters),
            None if character.is_alphanumeric() || character == '\'' => said.push(character),
            None if character == '’' => said.push('\''),
            // The marks some scripts write above or below their letters, which
            // are half of how a word sounds.
            None if is_a_mark_on_a_letter(character) => said.push(character),
            None => {}
        }
    }
    said
}

fn in_latin(character: char) -> Option<&'static str> {
    Some(match character.to_lowercase().next().unwrap_or(character) {
        'α' | 'ά' => "a",
        'β' => "v",
        'γ' => "g",
        'δ' => "d",
        'ε' | 'έ' => "e",
        'ζ' => "z",
        'η' | 'ή' | 'ι' | 'ί' | 'ϊ' | 'ΐ' => "i",
        'θ' => "th",
        'κ' => "k",
        'λ' => "l",
        'μ' => "m",
        'ν' => "n",
        'ξ' => "x",
        'ο' | 'ό' | 'ω' | 'ώ' => "o",
        'π' => "p",
        'ρ' => "r",
        'σ' | 'ς' => "s",
        'τ' => "t",
        'υ' | 'ύ' | 'ϋ' | 'ΰ' => "y",
        'φ' => "f",
        'χ' => "ch",
        'ψ' => "ps",
        _ => return None,
    })
}

/// The vowel signs and tones of Hindi and Thai, which are not letters.
fn is_a_mark_on_a_letter(character: char) -> bool {
    matches!(u32::from(character), 0x0300..=0x036F | 0x0900..=0x097F | 0x0E00..=0x0E7F)
}

/// For each moment of a piece, whether there is nothing to be heard there: from
/// nought, where somebody may be speaking, to one.
fn nothing_to_hear(piece: &Piece, moments: usize) -> Vec<f32> {
    let step = (u64::from(RATE) * STEP_MS / 1_000) as usize;
    let levels: Vec<f64> = (0..moments)
        .map(|moment| {
            let around = (moment * step).saturating_sub(step / 2)..(moment * step + step / 2).min(piece.samples.len());
            match piece.samples.get(around) {
                Some(samples) if !samples.is_empty() => 20.0 * loudness(samples).max(0.5).log10(),
                _ => 0.0,
            }
        })
        .collect();
    let mut sorted = levels.clone();
    sorted.sort_by(f64::total_cmp);
    let loud = sorted[(sorted.len() - 1) * 95 / 100];
    levels.iter().map(|level| (((loud - NOTHING_BELOW - level) / 6.0) + 0.5).clamp(0.0, 1.0) as f32).collect()
}

/// The likeliest moments for the start and the end of each word, all taken
/// together.
///
/// Word after word, the best way of having this one end at each moment is kept,
/// with where it started and where the one before it ended: at the end the best
/// of all is followed back to the first word.
fn likeliest(voice: Voice, beliefs: &[Vec<f32>], words: &[&str], nothing: &[f32]) -> Vec<(usize, usize)> {
    let moments = nothing.len();
    let mut silence_before = Vec::with_capacity(moments + 1);
    silence_before.push(0.0f32);
    for nothing in nothing {
        silence_before.push(silence_before.last().copied().unwrap_or_default() + nothing * IN_SILENCE);
    }

    let mut best = vec![0.0f32; moments];
    let mut lasting: Vec<Vec<usize>> = Vec::with_capacity(words.len());
    let mut after: Vec<Vec<usize>> = Vec::with_capacity(words.len());
    for (at, word) in words.iter().enumerate() {
        let (mut started, came_after) = match at.checked_sub(1) {
            None => (vec![0.0; moments], vec![0; moments]),
            Some(before) => following(&best, voice.apart() * how_far_apart(words[before]), APART_AT_MOST * how_far_apart(words[before])),
        };
        for (started, belief) in started.iter_mut().zip(&beliefs[2 * at]) {
            *started += belief.max(FLOOR);
        }
        let expected = expected_moments(word);
        let mut lasts = vec![0; moments];
        for ends in 0..moments {
            let mut found = f32::NEG_INFINITY;
            for length in 0..=voice.longest_word().min(ends) {
                let starts = ends - length;
                let cost = voice.too_long() * (length as f32 - expected).max(0.0) * STEP_MS as f32 / 1_000.0
                    + if length == 0 { NO_TIME } else { 0.0 }
                    + silence_before[ends + 1]
                    - silence_before[starts];
                if started[starts] - cost > found {
                    found = started[starts] - cost;
                    lasts[ends] = length;
                }
            }
            best[ends] = found + beliefs[2 * at + 1][ends].max(FLOOR);
        }
        lasting.push(lasts);
        after.push(came_after);
    }

    let mut kept = Vec::with_capacity(words.len());
    let mut ends = first_best(&best);
    for (lasts, after) in lasting.iter().zip(&after).rev() {
        let starts = ends - lasts[ends];
        kept.push((starts, ends));
        ends = after[starts];
    }
    kept.reverse();
    kept
}

/// For each moment, the best of having the word before end at it or earlier,
/// less what the silence between the two costs a second and at the most, and
/// where it ended then.
fn following(best: &[f32], a_second: f32, at_most: f32) -> (Vec<f32>, Vec<usize>) {
    let cost: Vec<f32> = (0..best.len())
        .map(|length| {
            let beyond = (length as f32 * STEP_MS as f32 / 1_000.0 - HESITATION).max(0.0);
            (a_second * beyond).min(at_most)
        })
        .collect();
    (0..best.len())
        .map(|starts| {
            let mut found = (f32::NEG_INFINITY, 0);
            for ended in 0..=starts {
                let kept = best[ended] - cost[starts - ended];
                if kept > found.0 {
                    found = (kept, ended);
                }
            }
            found
        })
        .unzip()
}

/// How much a silence after this word is out of place: not at all at the end of
/// a sentence, a little after a comma, and wholly in the middle of one.
fn how_far_apart(word: &str) -> f32 {
    let closing = |character: char| matches!(character, '"' | '\'' | '”' | '’' | '»' | ')' | ']' | '」' | '』');
    match word.trim_end_matches(closing).chars().next_back() {
        Some('.' | '?' | '!' | '…' | '。' | '？' | '！' | '؟' | '।') => 0.0,
        Some(',' | ';' | ':' | '、' | '，' | '；' | '：' | '،' | '؛') => AFTER_A_COMMA,
        _ => 1.0,
    }
}

/// How long a word may last at no cost, in moments.
fn expected_moments(word: &str) -> f32 {
    let letters = word.chars().filter(|character| character.is_alphanumeric()).count();
    (250.0 + 75.0 * letters as f32) / STEP_MS as f32
}

/// The first of the greatest.
fn first_best(of: &[f32]) -> usize {
    let mut found = 0;
    for (at, value) in of.iter().enumerate() {
        if *value > of[found] {
            found = at;
        }
    }
    found
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::recording::tests::sounding;

    /// How wide what the stand-in for the model makes of a mark is: one number
    /// for each moment, and what is left over.
    pub(crate) const WIDE: usize = MOMENTS.next_multiple_of(32);

    /// A last step that changes nothing: what the model makes of a mark is
    /// already how much it believes in each moment.
    pub(crate) fn an_aligner() -> Aligner {
        let numbers = (0..MOMENTS * WIDE).map(|at| if at / WIDE == at % WIDE { 1.0 } else { 0.0 }).collect();
        Aligner { moments: Table { width: WIDE, numbers } }
    }

    /// What the model makes of a mark when it believes in these moments, each
    /// this much more than in any other.
    pub(crate) fn believing(in_moments: &[(usize, f32)]) -> Vec<f32> {
        let mut row = vec![0.0; WIDE];
        for (moment, how_much) in in_moments {
            row[*moment] = *how_much;
        }
        row
    }

    /// A piece of twenty seconds of voice, or of nothing where it is said to be.
    fn a_piece(quiet_ms: std::ops::Range<usize>) -> Piece {
        let mut samples = sounding(quiet_ms.start, 5_000);
        samples.extend(sounding(quiet_ms.len(), 5));
        samples.extend(sounding(20_000 - quiet_ms.end, 5_000));
        Piece { from_ms: 60_000, samples }
    }

    /// A word, with what the model believes of its start and of its end.
    type Believed<'a> = (&'a str, &'a [(usize, f32)], &'a [(usize, f32)]);

    /// Places these words, and answers in seconds of the piece.
    fn placed(piece: &Piece, said: &[Believed<'_>]) -> Vec<(f64, f64)> {
        placed_by(Voice::Speaking, piece, said)
    }

    fn placed_by(voice: Voice, piece: &Piece, said: &[Believed<'_>]) -> Vec<(f64, f64)> {
        let words: Vec<String> = said.iter().map(|(word, _, _)| word.to_string()).collect();
        let asked = Asked::about(&words).expect("words to pronounce");
        let mut tokens = Vec::new();
        let mut rows = vec![believing(&[])];
        for (_, starts, ends) in said {
            tokens.extend([7, 9, 9]);
            rows.extend([believing(&[]), believing(starts), believing(ends)]);
        }
        an_aligner()
            .place(voice, piece, &words, &asked, &tokens, &rows)
            .expect("placed")
            .into_iter()
            .map(|(from, to)| ((from - piece.from_ms) as f64 / 1_000.0, (to - piece.from_ms) as f64 / 1_000.0))
            .collect()
    }

    #[test]
    fn words_go_where_the_model_believes_them_to_be() {
        let piece = a_piece(0..0);
        let found = placed(
            &piece,
            &[("Hello", &[(10, 9.0)], &[(15, 9.0)]), ("there.", &[(16, 9.0)], &[(20, 9.0)]), ("Yes?", &[(150, 9.0)], &[(154, 9.0)])],
        );
        assert_eq!(found, [(0.8, 1.2), (1.28, 1.6), (12.0, 12.32)]);
    }

    /// The mistake the model makes most: sure of itself, it has the first word
    /// of a sentence start where the piece does, seconds before the others.
    #[test]
    fn a_word_left_behind_is_brought_back_to_its_sentence() {
        let found = placed(
            &a_piece(0..0),
            &[
                ("Shouldn't", &[(0, 9.0)], &[(80, 8.0), (1, 7.0)]),
                ("you", &[(81, 9.0)], &[(83, 9.0)]),
                ("be", &[(83, 9.0)], &[(85, 9.0)]),
                ("there?", &[(86, 9.0)], &[(90, 9.0)]),
            ],
        );
        assert!((5.5..6.4).contains(&found[0].0) && found[0].1 == 6.4, "{found:?}");
        assert_eq!(found[3], (6.88, 7.2));
    }

    #[test]
    fn a_silence_between_two_sentences_is_left_alone_and_so_is_somebody_thinking() {
        let said: [Believed<'_>; 4] = [
            ("Fine.", &[(5, 9.0)], &[(9, 9.0)]),
            ("Well", &[(120, 9.0)], &[(123, 9.0)]),
            ("I", &[(160, 9.0)], &[(161, 9.0)]),
            ("know.", &[(162, 9.0)], &[(166, 9.0)]),
        ];
        let found = placed(&a_piece(0..0), &said);
        assert_eq!(found, [(0.4, 0.72), (9.6, 9.84), (12.8, 12.88), (12.96, 13.28)]);
    }

    #[test]
    fn a_name_put_on_the_wrong_moment_goes_back_between_its_neighbours() {
        let found = placed(
            &a_piece(0..0),
            &[
                ("Come", &[(50, 9.0)], &[(53, 9.0)]),
                ("Tommy", &[(200, 6.0), (54, 5.0)], &[(204, 6.0), (58, 5.0)]),
                ("quick.", &[(60, 9.0)], &[(64, 9.0)]),
            ],
        );
        assert_eq!(found[1], (4.32, 4.64));
    }

    #[test]
    fn nothing_is_said_where_there_is_nothing_to_be_heard() {
        // Seven seconds of nothing, in the middle of which the model wavers.
        let found = placed(
            &a_piece(4_000..11_000),
            &[("Hello", &[(100, 5.0), (140, 4.5)], &[(104, 5.0), (144, 4.5)]), ("you.", &[(146, 9.0)], &[(150, 9.0)])],
        );
        assert_eq!(found[0], (11.2, 11.52));
    }

    #[test]
    fn a_word_never_lasts_longer_than_a_word_can() {
        let held: [Believed<'_>; 1] = [("Oh", &[(10, 9.0)], &[(60, 9.0)])];
        let found = placed(&a_piece(0..0), &held);
        assert!(found[0].1 - found[0].0 <= 2.0, "{found:?}");
        assert_eq!(placed_by(Voice::Singing, &a_piece(0..0), &held), [(0.8, 4.8)], "unless it is sung");
    }

    #[test]
    fn what_has_nothing_to_pronounce_comes_with_the_word_before() {
        let words = ["Hello".to_string(), "\u{266a}".to_string()];
        let asked = Asked::about(&words).expect("asked");
        assert_eq!(asked.text, "Hello<timestamp><timestamp>");
        let rows = [believing(&[]), believing(&[(10, 9.0)]), believing(&[(15, 9.0)])];
        let found = an_aligner().place(Voice::Speaking, &a_piece(0..0), &words, &asked, &[7, 9, 9], &rows).expect("placed");
        assert_eq!(found, [(60_800, 61_200), (61_200, 61_200)]);
        assert!(Asked::about(&["...".to_string()]).is_none());
    }

    #[test]
    fn an_answer_to_another_question_is_no_answer() {
        let words = ["Hello".to_string(), "you.".to_string()];
        let asked = Asked::about(&words).expect("asked");
        let place = |tokens: &[u32], rows: &[Vec<f32>]| an_aligner().place(Voice::Speaking, &a_piece(0..0), &words, &asked, tokens, rows);
        let right = vec![believing(&[]); 6];
        assert!(place(&[7, 9, 9, 7, 9, 9], &right).is_some());
        assert!(place(&[7, 9, 9], &right).is_none(), "marks are missing");
        assert!(place(&[7, 9, 9, 7, 9, 9], &right[..4]).is_none(), "rows are missing");
        assert!(place(&[7, 9, 9, 7, 9, 9], &vec![vec![0.0; 4]; 6]).is_none(), "rows of another model");
        assert!(place(&[], &right).is_none());
    }

    #[test]
    fn the_model_is_given_letters_it_can_pronounce() {
        assert_eq!(pronounced("don’t,"), "don't");
        assert_eq!(pronounced("«Été!»"), "Été");
        assert_eq!(pronounced("Χαίρετε;"), "chairete");
        assert_eq!(pronounced("Θάλασσα"), "thalassa");
        assert_eq!(pronounced("नमस्ते"), "नमस्ते");
        assert_eq!(pronounced("<timestamp>"), "timestamp", "nothing written in a video is a mark");
    }
}
