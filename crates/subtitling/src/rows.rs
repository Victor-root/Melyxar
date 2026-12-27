//! How the text of a cue falls on the screen: one row when it fits, two rows
//! of about the same length otherwise, cut where a reader would breathe.

use crate::ROW;
use crate::sentences::ends_a_sentence;
use crate::text::{LEANS_ON_THE_NEXT, append, ends_on_a_pause, joined, pieces, width};

/// The text on one or two rows, separated by a line break.
///
/// The second row is the longer one when they cannot be equal. A cut after a
/// comma is worth rows a little less even, and one between two sentences more
/// still: each then has a row of its own. Text too long for two rows is
/// still given only two: a third would climb over the picture, and the screen
/// breaks a row too long on its own.
pub(crate) fn on_rows(text: &str) -> String {
    let whole = width(text);
    if whole <= ROW {
        return text.to_string();
    }
    let pieces = pieces(text);
    let mut first = String::new();
    let mut best: Option<(i64, usize)> = None;
    for (at, piece) in pieces.iter().enumerate().take(pieces.len().saturating_sub(1)) {
        append(&mut first, piece);
        let above = width(&first);
        let below = whole.saturating_sub(above + 1);
        let overflow = above.saturating_sub(ROW) + below.saturating_sub(ROW);
        let mut cost = above.abs_diff(below) as i64 + 20 * overflow as i64;
        if above > below {
            cost += 3;
        }
        if ends_a_sentence(piece, pieces.get(at + 1).map(String::as_str)) {
            cost -= 26;
        } else if ends_on_a_pause(piece) {
            cost -= 14;
        } else if width(piece) <= LEANS_ON_THE_NEXT {
            cost += 6;
        }
        if best.is_none_or(|(least, _)| cost < least) {
            best = Some((cost, at + 1));
        }
    }
    match best {
        Some((_, cut)) => {
            let row = |pieces: &[String]| joined(pieces.iter().map(String::as_str));
            format!("{}\n{}", row(&pieces[..cut]), row(&pieces[cut..]))
        }
        None => text.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_short_text_stays_on_one_row() {
        assert_eq!(on_rows("Where were you?"), "Where were you?");
        assert_eq!(on_rows(""), "");
    }

    #[test]
    fn a_long_text_falls_on_two_rows_of_about_the_same_length() {
        assert_eq!(
            on_rows("I'm sorry, but I really have to get back to work before they notice."),
            "I'm sorry, but I really have\nto get back to work before they notice."
        );
    }

    #[test]
    fn a_comma_is_a_better_place_than_the_exact_middle() {
        assert_eq!(
            on_rows("When we finally got to the lake house, there was nobody there at all."),
            "When we finally got to the lake house,\nthere was nobody there at all."
        );
    }

    #[test]
    fn two_sentences_have_a_row_each() {
        assert_eq!(
            on_rows("You mean be a traitor? A traitor? A traitor to what? A traitor to journalism?"),
            "You mean be a traitor? A traitor?\nA traitor to what? A traitor to journalism?"
        );
    }

    #[test]
    fn a_row_does_not_end_on_an_article() {
        let rows = on_rows("Il faudrait vraiment que quelqu'un répare la porte de la cuisine demain.");
        let first = rows.lines().next().expect("a row");
        assert!(!first.ends_with(" la") && !first.ends_with(" de"), "{rows}");
        assert!(rows.lines().all(|row| width(row) <= ROW), "{rows}");
    }

    #[test]
    fn characters_without_spaces_are_cut_too_and_stay_together() {
        assert_eq!(
            on_rows("昨日は湖の家に行きましたが、誰もいなかったので帰りました。"),
            "昨日は湖の家に行きましたが、\n誰もいなかったので帰りました。"
        );
    }

    #[test]
    fn one_endless_word_is_left_as_it_is() {
        let word = "a".repeat(60);
        assert_eq!(on_rows(&word), word);
    }
}
