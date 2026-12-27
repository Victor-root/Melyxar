//! Where a sentence ends, in the words of a recording and in the cues of a
//! subtitle.

use std::ops::Range;

use crate::Cue;
use crate::text::{CLOSING, is_unspaced};

/// Words that end in a full stop without ending the sentence, in the
/// languages where a title comes before a name.
const ABBREVIATIONS: [&str; 17] = [
    "mr", "mrs", "ms", "dr", "st", "jr", "sr", "vs", "etc", "prof", "mme", "mlle", "ste", "hr", "fr", "sra", "sig",
];

/// A silence this long between two cues ends whatever was being said.
const LONGEST_SILENCE_MS: u64 = 1_500;
/// The most cues taken for one sentence: past it the marks are missing, and
/// what follows is something else.
const MOST_CUES: usize = 5;

/// Whether a word closes a sentence, knowing the word after it, if there is
/// one.
///
/// A stop that belongs to an abbreviation or an initial does not, and neither
/// does one followed by a small letter: the sentence goes on after it. A cut
/// missed costs nothing, a wrong one leaves two halves that mean nothing, so
/// the doubtful cases are left whole.
pub fn ends_a_sentence(word: &str, next: Option<&str>) -> bool {
    let bare = word.trim_end_matches(|character: char| CLOSING.contains(&character) || character.is_whitespace());
    let Some(mark) = bare.chars().next_back() else {
        return false;
    };
    if !matches!(mark, '.' | '?' | '!' | '…' | '。' | '？' | '！' | '؟') {
        return false;
    }
    let goes_on = next
        .and_then(|next| next.chars().find(|character| character.is_alphanumeric()))
        .is_some_and(|first| first.is_lowercase());
    !goes_on && !(next.is_some() && mark == '.' && is_an_abbreviation(bare))
}

/// Whether the full stop a word ends on is its own: a title, an initial, or
/// letters each with their stop, as in "U.S.".
fn is_an_abbreviation(word: &str) -> bool {
    let Some(before) = word.strip_suffix('.') else {
        return false;
    };
    if before.ends_with('.') {
        return false;
    }
    let letters: Vec<char> = before.chars().filter(|character| character.is_alphabetic()).collect();
    let initials = before.split('.').all(|part| part.chars().filter(|c| c.is_alphabetic()).count() == 1);
    let lowered: String = letters.iter().flat_map(|character| character.to_lowercase()).collect();
    (initials && letters.iter().all(|letter| letter.is_uppercase() && !is_unspaced(*letter)))
        || ABBREVIATIONS.contains(&lowered.as_str())
}

/// What is written around a line that is sung rather than said.
const NOTES: [char; 3] = ['♪', '♫', '♬'];

/// Whether a line is sung: the notes around it are what says so.
pub fn is_sung(text: &str) -> bool {
    text.contains(NOTES)
}

/// The cues that make each sentence, in order: a sentence too long for one cue
/// runs over the ones after it, and only means something whole.
///
/// A sentence stops at its mark, and also at a silence: a line left without a
/// mark by the listening does not swallow what is said ten seconds later. A
/// line that is sung is never part of what is said around it.
pub fn sentences_of(cues: &[Cue]) -> Vec<Range<usize>> {
    let mut found: Vec<Range<usize>> = Vec::new();
    for (at, cue) in cues.iter().enumerate() {
        let goes_on = found.last().is_some_and(|open| {
            let last = &cues[at - 1];
            let word = last.text.split_whitespace().next_back().unwrap_or_default();
            open.len() < MOST_CUES
                && !is_sung(&last.text)
                && !is_sung(&cue.text)
                && cue.from_ms.saturating_sub(last.to_ms) < LONGEST_SILENCE_MS
                && !ends_a_sentence(word, cue.text.split_whitespace().next())
        });
        match found.last_mut() {
            Some(open) if goes_on => open.end = at + 1,
            _ => found.push(at..at + 1),
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sentence_ends_at_its_mark_whatever_closes_after_it() {
        for word in ["home.", "were?", "Stop!", "\"stop.\"", "(no!)", "何？", "は。", "well…", "حالك؟"] {
            assert!(ends_a_sentence(word, Some("Then")), "{word}");
            assert!(ends_a_sentence(word, None), "{word}");
        }
        for word in ["home", "well,", "", "\""] {
            assert!(!ends_a_sentence(word, Some("Then")), "{word}");
        }
    }

    #[test]
    fn a_title_or_an_initial_does_not_end_one_but_the_last_word_always_does() {
        for word in ["Mr.", "Dr.", "Mme.", "J.", "U.S.", "(Mrs."] {
            assert!(!ends_a_sentence(word, Some("Smith")), "{word}");
        }
        assert!(ends_a_sentence("U.S.", None));
        assert!(ends_a_sentence("Really...", Some("Smith")));
        assert!(ends_a_sentence("yes.", Some("Smith")));
    }

    #[test]
    fn a_small_letter_after_the_mark_means_the_sentence_goes_on() {
        assert!(!ends_a_sentence("Hmm...", Some("maybe")));
        assert!(!ends_a_sentence("\"Stop!\"", Some("he")));
        assert!(ends_a_sentence("Hmm...", Some("Maybe")));
        assert!(ends_a_sentence("ten.", Some("3")));
    }

    fn cues(lines: &[(u64, u64, &str)]) -> Vec<Cue> {
        lines.iter().map(|(from_ms, to_ms, text)| Cue { from_ms: *from_ms, to_ms: *to_ms, text: text.to_string() }).collect()
    }

    #[test]
    fn a_sentence_over_several_cues_is_found_whole() {
        let cues = cues(&[
            (0, 2_000, "So when we got to the lake house,"),
            (2_000, 4_000, "there was nobody there."),
            (4_100, 5_000, "Nobody at all."),
        ]);
        assert_eq!(sentences_of(&cues), [0..2, 2..3]);
    }

    #[test]
    fn a_silence_ends_a_sentence_that_has_no_mark() {
        let cues = cues(&[(0, 1_000, "The thing with the"), (9_000, 10_000, "Never mind.")]);
        assert_eq!(sentences_of(&cues), [0..1, 1..2]);
    }

    #[test]
    fn what_is_sung_is_never_part_of_what_is_said_around_it() {
        let cues = cues(&[
            (0, 1_000, "So I went and"),
            (1_000, 2_000, "♪ Come take my journey ♪"),
            (2_000, 3_000, "who is there?"),
        ]);
        assert_eq!(sentences_of(&cues), [0..1, 1..2, 2..3]);
    }

    #[test]
    fn lines_that_never_end_are_not_all_one_sentence() {
        let cues: Vec<Cue> = (0..12u64)
            .map(|at| Cue { from_ms: at * 1_000, to_ms: at * 1_000 + 900, text: "and then".to_string() })
            .collect();
        assert_eq!(sentences_of(&cues), [0..5, 5..10, 10..12]);
        assert!(sentences_of(&[]).is_empty());
    }
}
