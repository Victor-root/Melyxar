//! The words of a recording made into cues.
//!
//! Each word comes with the moment it is said, so nothing about time is
//! guessed: a cue comes up with its first word and stays until its last. What
//! is decided here is where one cue stops and the next begins. A sentence is a
//! cue of its own when it can be; one too long is cut where it breathes; and
//! short ones said in a rush are put together, two rows of somebody talking
//! fast being easier to follow than four flashes.

use crate::sentences::ends_a_sentence;
use crate::text::{LEANS_ON_THE_NEXT, ends_on_a_pause, joined, width};
use crate::words::tidied;
use crate::{Cue, LONGEST_CUE, Word};

/// A silence this long ends a cue, whether the sentence is over or not.
const SILENCE_MS: u64 = 700;
/// The longest a cue stays on the screen.
const LONGEST_SHOWN_MS: u64 = 7_000;
/// A cue is shown at least this long when what follows leaves the room.
const SHORTEST_SHOWN_MS: u64 = 1_000;
/// How long a cue stays once its last word is said and nothing follows.
const LINGERS_MS: u64 = 500;
/// The longest it may stay after its last word so as to be read.
const LINGERS_AT_MOST_MS: u64 = 2_500;
/// What is left between two cues, so the eye sees one replace the other.
const BETWEEN_MS: u64 = 80;
/// How many letters a second somebody reads while watching the picture.
const PACE: u64 = 17;

/// Two cues are put together only when the second follows this closely.
const TOGETHER_WITHIN_MS: u64 = 500;
/// The longest two cues put together may last.
const TOGETHER_AT_MOST_MS: u64 = 6_000;
/// A cue this short is worth putting with its neighbour.
const BRIEF_MS: u64 = 1_200;

/// The cues those words make, in order.
pub fn cues_of(words: &[Word]) -> Vec<Cue> {
    let words = tidied(words);
    let mut cut: Vec<&[Word]> = Vec::new();
    for phrase in phrases(&words) {
        cut_where_it_breathes(phrase, &mut cut);
    }
    timed(&put_together(&words, &cut))
}

/// The words cut at each end of sentence and at each silence.
fn phrases(words: &[Word]) -> impl Iterator<Item = &[Word]> {
    let mut from = 0;
    (1..=words.len()).filter_map(move |at| {
        let over = words.get(at).is_none_or(|next| {
            next.from_ms.saturating_sub(words[at - 1].to_ms) >= SILENCE_MS
                || ends_a_sentence(&words[at - 1].text, Some(&next.text))
        });
        over.then(|| {
            let phrase = &words[from..at];
            from = at;
            phrase
        })
    })
}

fn text_of(words: &[Word]) -> String {
    joined(words.iter().map(|word| word.text.as_str()))
}

/// How long it takes to say those words, from the first to the last.
fn lasts(words: &[Word]) -> u64 {
    match (words.first(), words.last()) {
        (Some(first), Some(last)) => last.to_ms.saturating_sub(first.from_ms),
        _ => 0,
    }
}

/// Cuts a phrase too long for one cue into cues of about the same length: after
/// a comma rather than anywhere else, where whoever speaks takes a breath, and
/// never leaving an article alone at the end.
///
/// Every way of cutting it is weighed, not one cut after the other: a first cut
/// that looks best on its own can leave only bad ones for the rest.
fn cut_where_it_breathes<'a>(phrase: &'a [Word], found: &mut Vec<&'a [Word]>) {
    let whole = width(&text_of(phrase));
    let parts = whole.div_ceil(LONGEST_CUE).max(lasts(phrase).div_ceil(LONGEST_SHOWN_MS) as usize);
    if phrase.len() < 2 || parts < 2 {
        if !phrase.is_empty() {
            found.push(phrase);
        }
        return;
    }
    let even = (whole / parts).max(1) as i64;

    // The least it costs to cut the first `at` words, and where the last of
    // those cuts begins.
    let mut least = vec![(0i64, 0usize); phrase.len() + 1];
    for at in 1..=phrase.len() {
        let mut best: Option<(i64, usize)> = None;
        for from in (0..at).rev() {
            let cue = &phrase[from..at];
            let own = width(&text_of(cue));
            if from + 1 < at && (own > LONGEST_CUE || lasts(cue) > LONGEST_SHOWN_MS) {
                break;
            }
            let uneven = (own as i64 - even) * 100 / even;
            let cost = least[from].0 + A_CUE + uneven * uneven / 100 + cut_after(phrase, at);
            if best.is_none_or(|(lowest, _)| cost < lowest) {
                best = Some((cost, from));
            }
        }
        least[at] = best.unwrap_or((0, 0));
    }

    let mut ends = vec![phrase.len()];
    while let Some(from) = ends.last().map(|end| least[*end].1).filter(|from| *from > 0) {
        ends.push(from);
    }
    let mut from = 0;
    for end in ends.into_iter().rev() {
        found.push(&phrase[from..end]);
        from = end;
    }
}

/// What one more cue costs, so a phrase is not cut more than it has to be.
const A_CUE: i64 = 40;

/// What it costs to cut a phrase after its first `at` words: less where a
/// reader pauses or whoever speaks breathes, more after a word that leans on
/// the next one. Its end costs nothing.
fn cut_after(phrase: &[Word], at: usize) -> i64 {
    let Some(next) = phrase.get(at) else {
        return 0;
    };
    let last = &phrase[at - 1];
    let breath = next.from_ms.saturating_sub(last.to_ms).min(600) as i64 / 12;
    let place = if ends_on_a_pause(&last.text) {
        0
    } else if width(&last.text) <= LEANS_ON_THE_NEXT {
        85
    } else {
        60
    };
    place - breath
}

/// Puts with the cue before it a cue that follows it closely, when either is
/// too brief or said too fast to be read on its own and both fit two rows.
fn put_together<'a>(words: &'a [Word], cut: &[&'a [Word]]) -> Vec<&'a [Word]> {
    let mut found: Vec<Range> = Vec::with_capacity(cut.len());
    let mut at = 0;
    for part in cut {
        let this = Range { from: at, to: at + part.len() };
        at = this.to;
        let joins = found.last().is_some_and(|last| {
            let (before, both) = (&words[last.from..last.to], &words[last.from..this.to]);
            let apart = part[0].from_ms.saturating_sub(before[before.len() - 1].to_ms);
            apart < TOGETHER_WITHIN_MS
                && width(&text_of(both)) <= LONGEST_CUE
                && lasts(both) <= TOGETHER_AT_MOST_MS
                && (is_hard_to_read(before) || is_hard_to_read(part))
        });
        match found.last_mut() {
            Some(last) if joins => last.to = this.to,
            _ => found.push(this),
        }
    }
    found.into_iter().map(|range| &words[range.from..range.to]).collect()
}

struct Range {
    from: usize,
    to: usize,
}

/// Whether those words go by too fast, or too briefly, to be read in the time
/// it takes to say them.
fn is_hard_to_read(words: &[Word]) -> bool {
    let time = lasts(words);
    time < BRIEF_MS || width(&text_of(words)) as u64 * 1_000 > PACE * time
}

/// When each cue is shown: from its first word to its last, then a little
/// longer, as far as the next one leaves the room.
fn timed(cues: &[&[Word]]) -> Vec<Cue> {
    cues.iter()
        .enumerate()
        .map(|(at, words)| {
            let text = text_of(words);
            let from_ms = words[0].from_ms;
            let said_ms = words[words.len() - 1].to_ms;
            let read_ms = from_ms + width(&text) as u64 * 1_000 / PACE;
            let wanted = (said_ms + LINGERS_MS)
                .max(from_ms + SHORTEST_SHOWN_MS)
                .max(read_ms.min(said_ms + LINGERS_AT_MOST_MS));
            let room = cues.get(at + 1).map_or(u64::MAX, |next| next[0].from_ms.saturating_sub(BETWEEN_MS));
            Cue { from_ms, to_ms: wanted.min(room).max(from_ms + 1), text }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::words::tests::said;

    /// The words of a text said at an even pace: `each` for a word, `apart`
    /// between two.
    fn evenly(text: &str, from_ms: u64, each: u64, apart: u64) -> Vec<Word> {
        text.split_whitespace()
            .enumerate()
            .map(|(at, word)| {
                let from_ms = from_ms + at as u64 * (each + apart);
                Word { text: word.to_string(), from_ms, to_ms: from_ms + each }
            })
            .collect()
    }

    fn texts(cues: &[Cue]) -> Vec<&str> {
        cues.iter().map(|cue| cue.text.as_str()).collect()
    }

    #[test]
    fn a_cue_comes_up_with_its_first_word_and_leaves_after_its_last() {
        let cues = cues_of(&said(&[
            ("This", 106_910, 107_100),
            ("blade", 107_100, 107_500),
            ("has", 107_500, 107_700),
            ("a", 107_700, 107_800),
            ("dark", 107_800, 108_300),
            ("past.", 108_300, 109_240),
        ]));
        assert_eq!(cues, [Cue { from_ms: 106_910, to_ms: 109_740, text: "This blade has a dark past.".into() }]);
    }

    #[test]
    fn two_sentences_are_two_cues_when_there_is_time_to_read_them() {
        let mut words = evenly("Where have you been all this time?", 0, 280, 20);
        words.extend(evenly("I was waiting for you at home.", 2_200, 280, 20));
        let cues = cues_of(&words);
        assert_eq!(texts(&cues), ["Where have you been all this time?", "I was waiting for you at home."]);
        assert_eq!(cues[0].to_ms, 2_120, "a breath is left between the two");
    }

    #[test]
    fn short_replies_in_a_rush_share_a_cue() {
        let mut words = evenly("Where were you?", 0, 150, 10);
        words.extend(evenly("At home.", 600, 150, 10));
        assert_eq!(texts(&cues_of(&words)), ["Where were you? At home."]);
    }

    #[test]
    fn a_silence_ends_a_cue_even_without_a_mark() {
        let mut words = evenly("So the thing is", 0, 200, 20);
        words.extend(evenly("we never went back there", 3_000, 200, 20));
        let cues = cues_of(&words);
        assert_eq!(texts(&cues), ["So the thing is", "we never went back there"]);
        assert_eq!((cues[1].from_ms, cues[0].to_ms), (3_000, 1_360), "nothing stays up over the silence");
    }

    #[test]
    fn a_long_sentence_is_cut_at_its_comma() {
        let text = "This is a rather long beginning to the sentence, and then an equally long ending that keeps going on and on";
        let cues = cues_of(&evenly(text, 0, 200, 20));
        assert_eq!(cues.len(), 2);
        assert!(cues[0].text.ends_with("sentence,"), "{cues:?}");
    }

    #[test]
    fn a_long_sentence_without_a_comma_is_cut_where_whoever_speaks_breathes() {
        let mut words = evenly("we were all standing there in the middle of the road waiting", 0, 180, 10);
        words.extend(evenly("for somebody to come and tell us what we should do", 12 * 190 + 450, 180, 10));
        let cues = cues_of(&words);
        assert_eq!(cues.len(), 2);
        assert!(cues[0].text.ends_with("waiting"), "{cues:?}");
    }

    #[test]
    fn words_said_slowly_do_not_stay_up_too_long() {
        let cues = cues_of(&evenly("I have been waiting all this time for one to wake me", 0, 900, 300));
        assert!(cues.len() >= 2, "{cues:?}");
        assert!(cues.iter().all(|cue| cue.to_ms - cue.from_ms <= LONGEST_SHOWN_MS + LINGERS_MS), "{cues:?}");
    }

    #[test]
    fn no_cue_is_wider_than_two_rows_nor_runs_over_the_next_one() {
        let text = "you know what I mean and then he goes and tells everybody about it which is not what we said at all ".repeat(6);
        let cues = cues_of(&evenly(&text, 1_000, 130, 10));
        assert!(cues.len() > 5);
        assert!(cues.iter().all(|cue| width(&cue.text) <= LONGEST_CUE), "{cues:?}");
        assert!(cues.windows(2).all(|pair| pair[0].to_ms < pair[1].from_ms), "{cues:?}");
        assert_eq!(texts(&cues).join(" "), text.trim(), "no word is lost");
    }

    #[test]
    fn a_brief_cue_stays_long_enough_to_be_read_when_nothing_follows() {
        let cues = cues_of(&said(&[("No.", 5_000, 5_150)]));
        assert_eq!((cues[0].from_ms, cues[0].to_ms), (5_000, 6_000));
        let hurried = cues_of(&evenly("That is absolutely not what I was trying to tell you people", 0, 80, 5));
        assert_eq!(hurried[0].to_ms, 3_470, "about as long as it takes to read");
    }

    #[test]
    fn a_title_before_a_name_is_not_the_end_of_a_sentence() {
        let cues = cues_of(&evenly("I would like to see Mr. Bartholomew right now please.", 0, 250, 20));
        assert_eq!(cues.len(), 1, "{cues:?}");
    }

    #[test]
    fn characters_without_spaces_make_cues_too() {
        let words = said(&[
            ("昨日は湖の家に行きましたが、誰もいなかったのでそのまま帰ることにしました。", 0, 6_000),
            ("残念でした。", 6_200, 7_300),
        ]);
        let cues = cues_of(&words);
        assert_eq!(cues.len(), 2, "{cues:?}");
        assert!(cues[0].text.starts_with("昨日は") && !cues[0].text.contains(' '), "{cues:?}");
    }

    #[test]
    fn nothing_said_is_no_cue() {
        assert!(cues_of(&[]).is_empty());
        assert!(cues_of(&said(&[(" ", 0, 100)])).is_empty());
    }
}
