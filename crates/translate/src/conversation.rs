//! What the model is shown, and whether what it answers can be a translation.

use melyxar_subtitling::width;
use serde::Serialize;

use crate::Language;

/// How many sentences the conversation holds before its beginning is let go.
const LONGEST: usize = 16;
/// How many are kept then. Letting go of many at once and seldom is what
/// spares the model reading everything again at each sentence: as long as
/// nothing is let go, it goes on from where it was.
const KEPT: usize = 6;

/// Who says a message of the conversation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Speaker {
    /// Whoever asks for the translation.
    User,
    /// The model.
    Assistant,
}

/// One message of the conversation, as the engine takes it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Message {
    #[serde(rename = "role")]
    pub by: Speaker,
    #[serde(rename = "content")]
    pub text: String,
}

/// The sentences translated so far, told to the model as if it had been handed
/// them one at a time: it sees what was said and what it made of it, and can
/// only answer about the last.
///
/// Told in any other way, as notes at the top of the question, the model
/// sometimes translated the notes and not the sentence.
pub(crate) struct Conversation {
    into: Language,
    turns: Vec<(String, String)>,
}

impl Conversation {
    pub(crate) fn new(into: Language) -> Self {
        Self { into, turns: Vec::new() }
    }

    /// The conversation, ending on this sentence to translate.
    pub(crate) fn asking(&self, said: &str) -> Vec<Message> {
        let mut messages = Vec::with_capacity(2 * self.turns.len() + 1);
        for (said, answered) in &self.turns {
            messages.push(self.asked(said, messages.is_empty()));
            messages.push(Message { by: Speaker::Assistant, text: answered.clone() });
        }
        messages.push(self.asked(said, messages.is_empty()));
        messages
    }

    /// One sentence to translate. What is asked is said once, at the top of the
    /// conversation, in the words the model was taught to be asked in.
    fn asked(&self, said: &str, first: bool) -> Message {
        let text = if first {
            format!(
                "Translate the following text into {}. Note that you should only output the translated result without any additional explanation:\n\n{said}",
                self.into.name
            )
        } else {
            said.to_string()
        };
        Message { by: Speaker::User, text }
    }

    /// Keeps a sentence with what was made of it.
    pub(crate) fn remember(&mut self, said: String, answered: String) {
        self.turns.push((said, answered));
        if self.turns.len() >= LONGEST {
            self.turns.drain(..self.turns.len() - KEPT);
        }
    }
}

/// An answer on one line, without what surrounds it.
///
/// One of several paragraphs keeps them apart: a sentence has a translation of
/// one line, and an answer that goes on is judged for what it is.
pub(crate) fn bare(answer: &str) -> String {
    let lines: Vec<&str> = answer.lines().map(str::trim).filter(|line| !line.is_empty()).collect();
    lines.join(if lines.len() > 2 { "\n" } else { " " })
}

/// Marks of the way a model is spoken to, which are never part of an answer.
const MACHINERY: [&str; 4] = ["<|", "|>", "</", "```"];
/// The same word this many times running is a model going round.
const GOING_ROUND: usize = 8;

/// Whether an answer can be the translation of what was said.
///
/// Not whether it is a good one, which nothing here can tell: whether it is one
/// at all. A model lost for words answers with nothing, repeats itself, or
/// comments on what it was asked, and each of those shows without knowing
/// either language.
pub(crate) fn is_believable(said: &str, answer: &str) -> bool {
    if !answer.chars().any(char::is_alphanumeric) || answer.contains('\n') {
        return false;
    }
    if MACHINERY.iter().any(|mark| answer.contains(mark) && !said.contains(mark)) {
        return false;
    }
    // Languages differ in length, short sentences more than long ones.
    if width(answer) > 3 * width(said) + 40 {
        return false;
    }
    longest_run(answer) < GOING_ROUND.max(2 * longest_run(said))
}

/// How many times running the same word comes back, at the most.
fn longest_run(text: &str) -> usize {
    let mut longest = 0;
    let mut run = 0;
    let mut before = String::new();
    for word in text.split_whitespace() {
        let word: String = word.chars().filter(|character| character.is_alphanumeric()).flat_map(char::to_lowercase).collect();
        if word.is_empty() {
            continue;
        }
        run = if word == before { run + 1 } else { 1 };
        longest = longest.max(run);
        before = word;
    }
    longest
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::language;

    fn conversation() -> Conversation {
        Conversation::new(language("fr").expect("a language offered"))
    }

    #[test]
    fn what_is_asked_is_said_once_and_each_sentence_comes_with_what_was_made_of_it() {
        let mut conversation = conversation();
        let alone = conversation.asking("Hello.");
        assert_eq!(alone.len(), 1);
        assert!(alone[0].text.starts_with("Translate the following text into French.") && alone[0].text.ends_with("\n\nHello."));

        conversation.remember("Hello.".into(), "Bonjour.".into());
        let after = conversation.asking("Sit down.");
        assert_eq!(after.iter().map(|message| message.by).collect::<Vec<_>>(), [Speaker::User, Speaker::Assistant, Speaker::User]);
        assert_eq!(after[0], alone[0], "what the model has read already does not change");
        assert_eq!(after[1].text, "Bonjour.");
        assert_eq!(after[2].text, "Sit down.");
    }

    #[test]
    fn a_long_conversation_lets_go_of_its_beginning_many_sentences_at_once() {
        let mut conversation = conversation();
        for at in 0..LONGEST - 1 {
            conversation.remember(format!("Line {at}."), format!("Ligne {at}."));
        }
        assert_eq!(conversation.asking("Next.").len(), 2 * (LONGEST - 1) + 1);
        conversation.remember("Line 15.".into(), "Ligne 15.".into());
        let after = conversation.asking("Next.");
        assert_eq!(after.len(), 2 * KEPT + 1);
        assert!(after[0].text.starts_with("Translate") && after[0].text.ends_with("Line 10."), "{:?}", after[0]);
    }

    #[test]
    fn a_message_is_written_the_way_the_engine_reads_it() {
        let written = serde_json::to_string(&conversation().asking("Hi.")[0]).expect("written");
        assert!(written.starts_with(r#"{"role":"user","content":"Translate"#), "{written}");
    }

    #[test]
    fn an_answer_is_put_on_one_line_unless_it_is_several_paragraphs() {
        assert_eq!(bare("  Bonjour.\n"), "Bonjour.");
        assert_eq!(bare("Bonjour,\nma chère."), "Bonjour, ma chère.");
        assert_eq!(bare("Un.\n\nDeux.\n\nTrois."), "Un.\nDeux.\nTrois.");
    }

    #[test]
    fn what_can_be_a_translation_is_believed() {
        for (said, answer) in [
            ("No.", "Non."),
            ("Hi!", "Salut, comment tu vas aujourd'hui ?"),
            ("Voss. Charles Voss.", "Voss. Charles Voss."),
            ("No, no, no, no, no, no!", "Non, non, non, non, non, non !"),
            ("おばあちゃん、お誕生日おめでとう!", "Joyeux anniversaire, mamie !"),
            ("Type </b> here.", "Tape </b> ici."),
        ] {
            assert!(is_believable(said, answer), "{answer}");
        }
    }

    #[test]
    fn nothing_a_comment_or_a_model_going_round_is_not() {
        for (said, answer) in [
            ("Hello.", ""),
            ("Hello.", "..."),
            ("Hello.", "Bonjour.\n\nNote : cette phrase peut aussi se traduire autrement.\n\nVoilà."),
            ("Hello.", "Bonjour.<|im_end|>"),
            ("Sorry.", "Voici la traduction demandée du texte que vous m'avez donné, en tenant compte de tout le contexte."),
            ("Stop it!", "Arrête arrête arrête arrête arrête arrête arrête arrête !"),
        ] {
            assert!(!is_believable(said, answer), "{answer}");
        }
    }
}
