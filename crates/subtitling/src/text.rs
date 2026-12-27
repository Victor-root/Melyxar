//! How much room a text takes, and how pieces of it are put side by side.

/// Whether a character belongs to a script written without spaces between its
/// words: Chinese characters, Japanese syllables, and their punctuation.
pub(crate) fn is_unspaced(character: char) -> bool {
    matches!(u32::from(character),
        0x2E80..=0x303E | 0x3041..=0x33FF | 0x3400..=0x4DBF | 0x4E00..=0x9FFF
        | 0xF900..=0xFAFF | 0xFE30..=0xFE4F | 0xFF00..=0xFF60 | 0xFFE0..=0xFFE6
        | 0x20000..=0x3FFFD)
}

/// Whether a character takes the room of two ordinary letters. Korean does,
/// and is written with spaces all the same.
fn is_wide(character: char) -> bool {
    is_unspaced(character) || matches!(u32::from(character), 0x1100..=0x115F | 0xAC00..=0xD7A3)
}

/// How wide a text is on the screen, counted in ordinary letters.
pub fn width(text: &str) -> usize {
    text.chars().map(|character| if is_wide(character) { 2 } else { 1 }).sum()
}

/// Puts a piece of text after another, with the space there is between two
/// words, and none between two characters of a script that has none.
pub(crate) fn append(text: &mut String, piece: &str) {
    let touching = match (text.chars().next_back(), piece.chars().next()) {
        (Some(before), Some(after)) => is_unspaced(before) && is_unspaced(after),
        _ => true,
    };
    if !touching {
        text.push(' ');
    }
    text.push_str(piece);
}

/// The pieces side by side, as one text.
pub(crate) fn joined<'a>(pieces: impl IntoIterator<Item = &'a str>) -> String {
    let mut text = String::new();
    for piece in pieces {
        append(&mut text, piece);
    }
    text
}

/// What closes a quotation or a bracket, which comes after the stop of the
/// sentence inside it.
pub(crate) const CLOSING: [char; 12] = ['"', '\'', '”', '’', ')', ']', '»', '」', '』', '）', '】', '›'];

/// A word this short is an article or a preposition in most languages, and is
/// better kept with the word after it than left alone at the end of a line.
pub(crate) const LEANS_ON_THE_NEXT: usize = 3;

/// What opens a quotation or a line of dialogue, which goes with the word
/// after it.
const OPENING: [char; 4] = ['«', '-', '–', '—'];

/// Whether a piece of text ends on a mark after which it is natural to pause.
pub(crate) fn ends_on_a_pause(piece: &str) -> bool {
    piece
        .trim_end_matches(|character: char| CLOSING.contains(&character) || character == NEVER_BROKEN)
        .ends_with([',', ';', ':', '.', '?', '!', '…', '、', '，', '；', '：', '。', '？', '！', '،', '؛', '؟'])
}

/// The space that holds what is on each side of it together.
const NEVER_BROKEN: char = '\u{a0}';

/// Whether a line may be broken at this character.
fn is_a_break(character: char) -> bool {
    character.is_whitespace() && !matches!(character, NEVER_BROKEN | '\u{202f}' | '\u{2007}')
}

/// The smallest places a text may be cut at: its words, and each character of
/// a script that puts no space between them, its punctuation staying with it.
///
/// A mark standing on its own stays with the word it goes with, the space
/// between them made one that never breaks: French leaves a space before a
/// question mark, and one alone at the start of a row looks like a mistake.
pub(crate) fn pieces(text: &str) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    let mut opening: Option<String> = None;
    for word in text.split(is_a_break).filter(|word| !word.is_empty()) {
        if word.chars().all(|character| OPENING.contains(&character)) {
            opening = Some(format!("{}{word}{NEVER_BROKEN}", opening.unwrap_or_default()));
            continue;
        }
        if !word.chars().any(char::is_alphanumeric)
            && opening.is_none()
            && let Some(last) = found.last_mut()
        {
            last.push(NEVER_BROKEN);
            last.push_str(word);
            continue;
        }
        if let Some(opening) = opening.take() {
            found.push(opening + word);
            continue;
        }
        let mut open = false;
        for character in word.chars() {
            let stays = character.is_ascii_punctuation() || CLOSING.contains(&character) || ends_on_a_pause(character.encode_utf8(&mut [0; 4]));
            match found.last_mut() {
                Some(last) if open && (stays || !(is_unspaced(character) || last.chars().next_back().is_some_and(is_unspaced))) => {
                    last.push(character);
                }
                _ => found.push(character.to_string()),
            }
            open = true;
        }
    }
    found.extend(opening);
    found
}

/// The text set the French way: a space that never breaks before a mark made
/// of two parts, and inside the quotation marks.
pub fn set_in_french(text: &str) -> String {
    let characters: Vec<char> = text.chars().collect();
    let mut set = String::with_capacity(text.len() + 8);
    for (at, character) in characters.iter().copied().enumerate() {
        let next = characters.get(at + 1).copied();
        let before = set.chars().next_back();
        let takes_a_space = match character {
            '?' | '!' => before.is_some_and(|before| !matches!(before, '?' | '!' | '(' | '[')),
            // Not the one inside an hour or an address.
            ':' | ';' => before.is_some() && next.is_none_or(char::is_whitespace),
            '»' => before.is_some(),
            _ => false,
        };
        if takes_a_space {
            while set.ends_with(char::is_whitespace) {
                set.pop();
            }
            set.push(NEVER_BROKEN);
        }
        if before == Some('«') {
            set.push(NEVER_BROKEN);
            if character.is_whitespace() {
                continue;
            }
        }
        set.push(character);
    }
    set
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chinese_character_takes_the_room_of_two_letters() {
        assert_eq!(width("Hello"), 5);
        assert_eq!(width("你好"), 4);
        assert_eq!(width("안녕"), 4);
        assert_eq!(width("été"), 3);
    }

    #[test]
    fn words_are_put_side_by_side_with_a_space_and_characters_without() {
        assert_eq!(joined(["Hello", "there."]), "Hello there.");
        assert_eq!(joined(["お", "母", "さん。"]), "お母さん。");
        assert_eq!(joined(["안녕", "하세요"]), "안녕 하세요");
        assert_eq!(joined(["iPhone", "を", "買う"]), "iPhone を買う");
        assert_eq!(joined([]), "");
    }

    #[test]
    fn a_text_is_cut_at_its_words_or_at_its_characters() {
        assert_eq!(pieces("Well, that's it."), ["Well,", "that's", "it."]);
        assert_eq!(pieces("お母さん、今日は。"), ["お", "母", "さ", "ん、", "今", "日", "は。"]);
        assert_eq!(pieces("안녕 하세요"), ["안녕", "하세요"]);
        assert!(pieces("  ").is_empty());
    }

    #[test]
    fn a_mark_standing_on_its_own_stays_with_its_word() {
        assert_eq!(pieces("Où étais-tu ? Ici !"), ["Où", "étais-tu\u{a0}?", "Ici\u{a0}!"]);
        assert_eq!(pieces("Où\u{a0}? Là."), ["Où\u{a0}?", "Là."]);
        assert_eq!(pieces("- Oui. - « Non »"), ["-\u{a0}Oui.", "-\u{a0}«\u{a0}Non\u{a0}»"]);
        assert_eq!(pieces("?"), ["?"]);
    }

    #[test]
    fn a_french_text_has_its_spaces_where_they_go() {
        assert_eq!(set_in_french("Quoi? Non!"), "Quoi\u{a0}? Non\u{a0}!");
        assert_eq!(set_in_french("Quoi ? Non\u{a0}!"), "Quoi\u{a0}? Non\u{a0}!");
        assert_eq!(set_in_french("Quoi ?!"), "Quoi\u{a0}?!");
        assert_eq!(set_in_french("Il a dit: « Viens ! » à 10:30."), "Il a dit\u{a0}: «\u{a0}Viens\u{a0}!\u{a0}» à 10:30.");
        assert_eq!(set_in_french("«Viens»"), "«\u{a0}Viens\u{a0}»");
        assert_eq!(set_in_french("http://exemple.fr"), "http://exemple.fr");
        assert_eq!(set_in_french("!"), "!");
        assert_eq!(set_in_french(""), "");
    }

    #[test]
    fn a_pause_is_heard_after_its_mark_even_inside_a_quotation() {
        assert!(ends_on_a_pause("Well,"));
        assert!(ends_on_a_pause("\"stop.\""));
        assert!(ends_on_a_pause("ん、"));
        assert!(!ends_on_a_pause("that's"));
    }
}
