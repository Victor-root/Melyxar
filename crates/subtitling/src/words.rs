//! The words of a recording, with the moment each is said.

use crate::text::{is_unspaced, pieces, width};

/// One word as it was heard, and when.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Word {
    pub text: String,
    pub from_ms: u64,
    pub to_ms: u64,
}

/// A stretch of words said this many times in a row or more is the listening
/// going round, not somebody insisting.
const GOING_ROUND: usize = 6;
/// How many of those times are kept: enough to tell what was heard there.
const KEPT_OF_A_LOOP: usize = 2;
/// The longest stretch looked for going round.
const LONGEST_LOOP: usize = 12;

/// The words without the loops a listening model can fall into: the same few
/// words over and over, which are not what is being said. The first of them
/// are kept, the rest are dropped with their time.
///
/// Somebody saying "no" four or five times in a row is left alone.
pub fn without_loops(words: Vec<Word>) -> Vec<Word> {
    let said: Vec<String> = words
        .iter()
        .map(|word| word.text.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect())
        .collect();
    let mut kept = vec![true; words.len()];
    let mut at = 0;
    while at < words.len() {
        let round = (1..=LONGEST_LOOP).find_map(|length| {
            let times = 1 + (1..)
                .take_while(|turn| {
                    let from = at + turn * length;
                    from + length <= said.len() && said[from..from + length] == said[at..at + length]
                })
                .count();
            (times >= GOING_ROUND).then_some((length, times))
        });
        match round {
            Some((length, times)) => {
                kept[at + KEPT_OF_A_LOOP * length..at + times * length].fill(false);
                at += times * length;
            }
            None => at += 1,
        }
    }
    words.into_iter().zip(kept).filter_map(|(word, kept)| kept.then_some(word)).collect()
}

/// The words ready to be laid out: in order, none lasting longer than a word
/// can, and a run of a script without spaces, which comes as one long word,
/// taken apart into its characters with the time shared among them.
pub(crate) fn tidied(words: &[Word]) -> Vec<Word> {
    let mut found: Vec<Word> = Vec::with_capacity(words.len());
    for word in words {
        let text = word.text.trim();
        if text.is_empty() {
            continue;
        }
        let from_ms = word.from_ms.max(found.last().map_or(0, |last| last.from_ms));
        let to_ms = word.to_ms.clamp(from_ms, from_ms + longest(text));
        if text.chars().any(is_unspaced) {
            let parts = pieces(text);
            let whole = width(text).max(1) as u64;
            let mut before = 0;
            for part in parts {
                let after = before + width(&part) as u64;
                found.push(Word {
                    from_ms: from_ms + (to_ms - from_ms) * before / whole,
                    to_ms: from_ms + (to_ms - from_ms) * after / whole,
                    text: part,
                });
                before = after;
            }
        } else {
            found.push(Word { text: text.to_string(), from_ms, to_ms });
        }
    }
    found
}

/// The longest a word is believed to last. Past it the time given for it runs
/// over a silence, and the line it ends would stay up over nothing.
fn longest(text: &str) -> u64 {
    1_200 + 180 * width(text) as u64
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Words said one after the other, each given as its text, when it starts
    /// and when it ends.
    pub(crate) fn said(words: &[(&str, u64, u64)]) -> Vec<Word> {
        words
            .iter()
            .map(|(text, from_ms, to_ms)| Word { text: text.to_string(), from_ms: *from_ms, to_ms: *to_ms })
            .collect()
    }

    fn texts(words: &[Word]) -> Vec<&str> {
        words.iter().map(|word| word.text.as_str()).collect()
    }

    /// The words of a text, a fifth of a second each, one right after the other.
    fn steadily(text: &str) -> Vec<Word> {
        text.split_whitespace()
            .enumerate()
            .map(|(at, word)| Word { text: word.to_string(), from_ms: at as u64 * 200, to_ms: at as u64 * 200 + 180 })
            .collect()
    }

    #[test]
    fn a_phrase_going_round_is_kept_twice_and_what_follows_is_untouched() {
        let round = "I'm not going to do that. ".repeat(10);
        let kept = without_loops(steadily(&format!("Look out! {round}Fine.")));
        assert_eq!(
            texts(&kept).join(" "),
            "Look out! I'm not going to do that. I'm not going to do that. Fine."
        );
        assert_eq!(kept.last().map(|word| word.from_ms), Some(62 * 200), "what is kept keeps its own time");
    }

    #[test]
    fn somebody_insisting_is_not_a_loop() {
        for text in ["No, no, no, no, no!", "Come on, come on, come on!", "Go go go go go"] {
            assert_eq!(texts(&without_loops(steadily(text))).join(" "), text);
        }
        assert!(without_loops(Vec::new()).is_empty());
    }

    #[test]
    fn a_word_never_lasts_longer_than_a_word_can() {
        let tidy = tidied(&said(&[("Hello", 1_000, 9_000), ("there.", 9_000, 9_400)]));
        assert_eq!((tidy[0].from_ms, tidy[0].to_ms), (1_000, 3_100));
        assert_eq!((tidy[1].from_ms, tidy[1].to_ms), (9_000, 9_400));
    }

    #[test]
    fn a_word_that_comes_before_the_last_one_is_put_after_it() {
        let tidy = tidied(&said(&[("one", 2_000, 2_300), ("two", 1_500, 1_900), (" ", 2_400, 2_500)]));
        assert_eq!(tidy.len(), 2, "what says nothing is not a word");
        assert_eq!((tidy[1].from_ms, tidy[1].to_ms), (2_000, 2_000));
    }

    #[test]
    fn a_run_without_spaces_is_taken_apart_with_its_time() {
        let tidy = tidied(&said(&[("今日は。", 1_000, 1_800)]));
        assert_eq!(texts(&tidy), ["今", "日", "は。"]);
        assert_eq!((tidy[1].from_ms, tidy[1].to_ms), (1_200, 1_400));
        assert_eq!(tidy[2].to_ms, 1_800);
    }
}
