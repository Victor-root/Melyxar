//! A sentence put back over the time it was said, once it has been translated.
//!
//! The sentence may have been said over several cues, and its translation is
//! rarely the same length: French takes about a fifth more room than English.
//! So the cues are made again for the translation. It is cut where it reads
//! well in its own language, and each part is given the time its share of the
//! sentence was said in, held to the moments the original cues changed.

use crate::text::{LEANS_ON_THE_NEXT, ends_on_a_pause, joined, pieces, width};
use crate::{Cue, LONGEST_CUE};

/// A moment this close to one where the original changed cue is that one: the
/// change was put there because whoever speaks breathed there.
const HELD_WITHIN_MS: u64 = 700;
/// No part is so short that it flashes by, in letters.
const SHORTEST_PART: usize = 12;
/// Nor so short in time, in milliseconds.
const SHORTEST_SHOWN_MS: u64 = 900;
/// A sentence that holds on one cue and was said within this is shown whole,
/// however many cues it was said over: whoever speaks may pause after a word,
/// and there is no cutting a translation at that word.
const WHOLE_WITHIN_MS: u64 = 6_000;

/// The cues of `text`, which says what `over` said, over the same time.
pub fn spread(text: &str, over: &[Cue]) -> Vec<Cue> {
    let (Some(first), Some(last)) = (over.first(), over.last()) else {
        return Vec::new();
    };
    let whole = width(text);
    let lasts = last.to_ms.saturating_sub(first.from_ms);
    let wanted = match whole <= LONGEST_CUE && lasts <= WHOLE_WITHIN_MS {
        true => 1,
        false => over.len().max(whole.div_ceil(LONGEST_CUE)),
    };
    let most = (whole / SHORTEST_PART).min((lasts / SHORTEST_SHOWN_MS) as usize).max(1);
    let parts = parts_of(&pieces(text), wanted.min(most));

    let shares: usize = parts.iter().map(|part| width(part)).sum();
    let mut before = 0;
    let mut from_ms = first.from_ms;
    let mut found: Vec<Cue> = Vec::with_capacity(parts.len());
    for (at, part) in parts.iter().enumerate() {
        before += width(part);
        let to_ms = if at + 1 == parts.len() {
            last.to_ms
        } else {
            moment_of(before, shares, over).clamp(from_ms, last.to_ms)
        };
        found.push(Cue { from_ms, to_ms, text: part.clone() });
        from_ms = to_ms;
    }
    found
}

/// The moment by which `before` letters out of `whole` were said, reading the
/// original cues as said at an even pace each.
fn moment_of(before: usize, whole: usize, over: &[Cue]) -> u64 {
    let letters: usize = over.iter().map(|cue| width(&cue.text)).sum();
    let said = before * letters / whole.max(1);
    let mut passed = 0;
    let mut moment = over.last().map_or(0, |cue| cue.to_ms);
    for (at, cue) in over.iter().enumerate() {
        let own = width(&cue.text).max(1);
        if said <= passed + own {
            let next = over.get(at + 1).map_or(cue.to_ms, |next| next.from_ms);
            moment = cue.from_ms + next.saturating_sub(cue.from_ms) * (said - passed) as u64 / own as u64;
            break;
        }
        passed += own;
    }
    over.iter()
        .skip(1)
        .map(|cue| cue.from_ms)
        .min_by_key(|change| change.abs_diff(moment))
        .filter(|change| change.abs_diff(moment) <= HELD_WITHIN_MS)
        .unwrap_or(moment)
}

/// The pieces of a text in `parts` parts of about the same length, cut after a
/// comma rather than in the middle of a phrase.
fn parts_of(pieces: &[String], parts: usize) -> Vec<String> {
    let mut found = Vec::with_capacity(parts);
    let mut rest = pieces;
    for left in (1..=parts).rev() {
        let at = if left == 1 { rest.len() } else { first_part(rest, left) };
        found.push(joined(rest[..at].iter().map(String::as_str)));
        rest = &rest[at..];
    }
    found.retain(|part| !part.is_empty());
    found
}

/// How many of the pieces make the first of `parts` parts.
fn first_part(pieces: &[String], parts: usize) -> usize {
    let whole: usize = pieces.iter().map(|piece| width(piece) + 1).sum();
    let share = whole / parts;
    let mut before = 0;
    let mut best: Option<(i64, usize)> = None;
    for (at, piece) in pieces.iter().enumerate().take(pieces.len().saturating_sub(1)) {
        before += width(piece) + 1;
        let mut cost = before.abs_diff(share) as i64 * 100 / share.max(1) as i64;
        if ends_on_a_pause(piece) {
            cost -= 40;
        } else if width(piece) <= LEANS_ON_THE_NEXT {
            cost += 20;
        }
        if best.is_none_or(|(least, _)| cost < least) {
            best = Some((cost, at + 1));
        }
    }
    best.map_or(pieces.len(), |(_, at)| at)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cue(from_ms: u64, to_ms: u64, text: &str) -> Cue {
        Cue { from_ms, to_ms, text: text.to_string() }
    }

    #[test]
    fn a_sentence_of_one_cue_keeps_its_time() {
        assert_eq!(
            spread("Où étais-tu ?", &[cue(1_000, 2_500, "Where were you?")]),
            [cue(1_000, 2_500, "Où étais-tu\u{a0}?")],
            "its mark held to its last word"
        );
    }

    #[test]
    fn a_sentence_over_two_cues_changes_where_the_original_did() {
        let over = [cue(0, 3_400, "So when we got to the lake house,"), cue(3_900, 7_400, "there was nobody there.")];
        assert_eq!(
            spread("Alors quand on est arrivés à la maison du lac, il n'y avait personne.", &over),
            [
                cue(0, 3_900, "Alors quand on est arrivés à la maison du lac,"),
                cue(3_900, 7_400, "il n'y avait personne."),
            ]
        );
    }

    #[test]
    fn a_sentence_that_holds_on_one_cue_is_not_cut_for_a_pause_in_it() {
        let over = [cue(0, 1_000, "So,"), cue(1_900, 4_700, "what brings you to the land of the gatekeepers?")];
        assert_eq!(
            spread("Alors, qu'est-ce qui t'amène dans le pays des gardiens ?", &over),
            [cue(0, 4_700, "Alors, qu'est-ce qui t'amène dans le pays des gardiens\u{a0}?")]
        );
    }

    #[test]
    fn a_translation_too_long_for_its_cue_is_given_two_over_the_same_time() {
        let over = [cue(10_000, 15_000, "That all he needs is a code book, a cyanide pill and he's in business, you see.")];
        let text = "Que tout ce dont il a besoin, c'est d'un livre de codes, d'une pilule de cyanure, et le voilà prêt à travailler, vous voyez.";
        let found = spread(text, &over);
        assert_eq!(found.len(), 2, "{found:?}");
        assert!(found.iter().all(|cue| width(&cue.text) <= LONGEST_CUE), "{found:?}");
        assert_eq!((found[0].from_ms, found[1].to_ms), (10_000, 15_000));
        assert_eq!(found[0].to_ms, found[1].from_ms);
        assert!((11_500..13_500).contains(&found[0].to_ms), "{found:?}");
    }

    #[test]
    fn a_translation_much_shorter_than_the_original_is_not_cut_into_crumbs() {
        let over = [cue(0, 1_500, "What on earth do you"), cue(1_500, 3_000, "think you are doing?")];
        assert_eq!(spread("Rien du tout.", &over), [cue(0, 3_000, "Rien du tout.")]);
    }

    #[test]
    fn no_part_flashes_by_however_long_the_translation() {
        let found = spread(&"mot ".repeat(60), &[cue(0, 1_500, "Hey!")]);
        assert_eq!(found.len(), 1, "there is no time to change");
    }

    #[test]
    fn every_word_of_the_translation_is_kept_in_order() {
        let over = [cue(0, 2_000, "One two three four five."), cue(2_100, 4_000, "Six seven eight nine."), cue(4_100, 7_000, "Ten.")];
        let text = "Un deux trois quatre cinq six sept huit neuf dix onze douze treize quatorze quinze seize.";
        let found = spread(text, &over);
        assert_eq!(found.iter().map(|cue| cue.text.as_str()).collect::<Vec<_>>().join(" "), text);
        assert!(found.windows(2).all(|pair| pair[0].to_ms == pair[1].from_ms && pair[0].from_ms < pair[0].to_ms));
    }

    #[test]
    fn a_translation_into_a_script_without_spaces_is_cut_too() {
        let over = [cue(0, 3_000, "Yesterday we went to the lake house,"), cue(3_000, 7_000, "but nobody was there so we went home.")];
        let text = "昨日は湖の家に行きましたが、誰もいなかったのでそのまま帰ることにしました。";
        let found = spread(text, &over);
        assert_eq!(found.len(), 2, "{found:?}");
        assert!(found[0].text.ends_with('、'), "{found:?}");
    }

    #[test]
    fn nothing_to_lay_over_gives_nothing() {
        assert!(spread("Bonjour.", &[]).is_empty());
        assert!(spread("", &[cue(0, 1_000, "Hello.")]).is_empty());
    }
}
