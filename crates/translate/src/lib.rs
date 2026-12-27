//! Subtitles turned into another language.
//!
//! What is asked of the model, and what is made of its answers, is here and
//! is pure: which cues make a sentence, what the model is shown of what was
//! said before, whether an answer can be a translation at all, and how it is
//! laid back over the time of the sentence. The model itself runs in a program
//! apart, behind `Engine`, which is handed a conversation and gives one answer
//! back.
//!
//! Nothing here knows about a database, a job or a download.

#![forbid(unsafe_code)]

mod conversation;
mod engine;
mod languages;

use melyxar_subtitling::{Cue, is_sung, sentences_of, set_in_french, spread};

pub use conversation::{Message, Speaker};
pub use engine::{Card, Engine, Error, Options, Tool};
pub use languages::{Language, language};

use conversation::{Conversation, bare, is_believable};

/// Whatever answers a conversation: the model, or what stands in for it.
pub trait Answers {
    type Error;

    /// The answer to the last message of the conversation.
    fn answer(&mut self, conversation: &[Message]) -> impl Future<Output = Result<String, Self::Error>> + Send;
}

/// What came of translating a subtitle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Translated {
    pub cues: Vec<Cue>,
    /// How many sentences there were to translate.
    pub sentences: usize,
    /// How many of them came back as they were: names and exclamations, or a
    /// subtitle that was in the language asked for all along.
    pub unchanged: usize,
    /// How many were left in the language they were said in, for want of an
    /// answer that could be a translation.
    pub given_up: usize,
}

impl Translated {
    /// Whether the subtitle was already in the language it was translated
    /// into, which its answers coming back word for word are what says it.
    pub fn was_already_there(&self) -> bool {
        self.sentences > 0 && self.unchanged * 10 >= self.sentences * 8
    }
}

/// Translates every cue of a subtitle into a language, keeping the time each
/// sentence is shown.
///
/// A sentence is translated whole, however many cues it runs over, and with
/// the sentences before it in sight, along with what was made of them: that is
/// what gives the end of a sentence a meaning, and what keeps two people
/// calling each other the same way from one line to the next.
///
/// An answer that cannot be a translation is asked for again with nothing
/// before it, since what came before may be what confused the model; failing
/// that the sentence stays as it was said, which is better than something
/// nobody said. A sung line is kept as it was heard: what a model makes of
/// lyrics is worse than the words that were sung.
///
/// `told` is given how far along it is, from nought to one, after each
/// sentence.
pub async fn translate<M: Answers>(
    cues: &[Cue],
    into: Language,
    model: &mut M,
    mut told: impl FnMut(f64),
) -> Result<Translated, M::Error> {
    let sentences = sentences_of(cues);
    let mut conversation = Conversation::new(into);
    let mut found = Translated { cues: Vec::with_capacity(cues.len()), sentences: 0, unchanged: 0, given_up: 0 };
    for (at, sentence) in sentences.iter().enumerate() {
        let over = &cues[sentence.clone()];
        let said = over.iter().map(|cue| cue.text.as_str()).collect::<Vec<_>>().join(" ");
        if is_sung(&said) || !said.chars().any(char::is_alphanumeric) {
            found.cues.extend_from_slice(over);
            told((at + 1) as f64 / sentences.len() as f64);
            continue;
        }

        found.sentences += 1;
        let mut answer = bare(&model.answer(&conversation.asking(&said)).await?);
        if !is_believable(&said, &answer) {
            tracing::debug!(said, answer, "translation: an answer that cannot be one, asked for again on its own");
            conversation = Conversation::new(into);
            answer = bare(&model.answer(&conversation.asking(&said)).await?);
        }
        if is_believable(&said, &answer) {
            if answer == said {
                found.unchanged += 1;
            }
            let set = if into.code == "fr" { set_in_french(&answer) } else { answer.clone() };
            found.cues.extend(spread(&set, over));
            conversation.remember(said, answer);
        } else {
            tracing::debug!(said, answer, "translation: a sentence is left as it was said");
            found.given_up += 1;
            found.cues.extend_from_slice(over);
            conversation = Conversation::new(into);
        }
        told((at + 1) as f64 / sentences.len() as f64);
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A model that says what it is told to, given the number of the question,
    /// from one, and the conversation.
    struct Says<F>(usize, F);

    impl<E: Send, F: FnMut(usize, &[Message]) -> Result<String, E> + Send> Answers for Says<F> {
        type Error = E;

        async fn answer(&mut self, conversation: &[Message]) -> Result<String, E> {
            self.0 += 1;
            (self.1)(self.0, conversation)
        }
    }

    fn says<E: Send, F: FnMut(usize, &[Message]) -> Result<String, E> + Send>(answer: F) -> Says<F> {
        Says(0, answer)
    }

    async fn into_french<E: Send>(
        cues: &[Cue],
        answer: impl FnMut(usize, &[Message]) -> Result<String, E> + Send,
    ) -> Result<Translated, E> {
        translate(cues, language("fr").expect("a language offered"), &mut says(answer), |_| {}).await
    }

    fn cue(from_ms: u64, to_ms: u64, text: &str) -> Cue {
        Cue { from_ms, to_ms, text: text.to_string() }
    }

    /// The last thing a conversation asks to be translated.
    fn asked(messages: &[Message]) -> String {
        messages.last().and_then(|message| message.text.rsplit("\n\n").next()).unwrap_or_default().to_string()
    }

    #[tokio::test]
    async fn a_sentence_over_two_cues_is_translated_whole_and_laid_back_over_both() {
        let cues = [
            cue(0, 2_400, "So when we got to the lake house,"),
            cue(2_500, 4_400, "there was nobody there."),
            cue(5_000, 6_000, "Nobody!"),
        ];
        let mut heard = Vec::new();
        let done = into_french(&cues, |turn, messages| -> Result<String, ()> {
            heard.push(asked(messages));
            Ok(match turn {
                1 => "Alors quand on est arrivés à la maison du lac, il n'y avait personne.",
                _ => "Personne !",
            }
            .to_string())
        })
        .await
        .expect("translated");
        assert_eq!(heard, ["So when we got to the lake house, there was nobody there.", "Nobody!"]);
        assert_eq!(
            done.cues,
            [
                cue(0, 2_500, "Alors quand on est arrivés à la maison du lac,"),
                cue(2_500, 4_400, "il n'y avait personne."),
                cue(5_000, 6_000, "Personne\u{a0}!"),
            ]
        );
        assert_eq!((done.sentences, done.unchanged, done.given_up), (2, 0, 0));
    }

    #[tokio::test]
    async fn an_answer_that_cannot_be_one_is_asked_for_again_with_nothing_before_it() {
        let cues = [cue(0, 1_000, "Good evening."), cue(1_500, 2_500, "I'm very sorry.")];
        let mut sizes = Vec::new();
        let done = into_french(&cues, |turn, messages| -> Result<String, ()> {
            sizes.push(messages.len());
            Ok(match turn {
                1 => "Bonsoir.",
                2 => "Juste avant : Bonsoir.\nBonsoir.\nVoici la traduction demandée, avec tout ce qui a été dit avant.",
                _ => "Je suis vraiment désolé.",
            }
            .to_string())
        })
        .await
        .expect("translated");
        assert_eq!(sizes, [1, 3, 1], "what was said before is shown, then left out");
        assert_eq!(done.cues[1].text, "Je suis vraiment désolé.");
        assert_eq!(done.given_up, 0);
    }

    #[tokio::test]
    async fn a_sentence_the_model_can_make_nothing_of_stays_as_it_was_said() {
        let cues = [cue(0, 1_000, "Hello there."), cue(2_000, 3_000, "Goodbye.")];
        let done = into_french(&cues, |turn, _| -> Result<String, ()> {
            Ok(if turn < 3 { String::new() } else { "Au revoir.".to_string() })
        })
        .await
        .expect("translated");
        assert_eq!(done.cues, [cue(0, 1_000, "Hello there."), cue(2_000, 3_000, "Au revoir.")]);
        assert_eq!(done.given_up, 1);
    }

    #[tokio::test]
    async fn a_sung_line_is_kept_as_heard_and_never_sent() {
        let cues = [cue(0, 1_000, "♪ Come take my journey ♪"), cue(1_000, 2_000, "..."), cue(3_000, 4_000, "Who is there?")];
        let mut told = Vec::new();
        let mut model = says(|turn, _: &[Message]| -> Result<String, ()> {
            assert_eq!(turn, 1, "what is sung and what says nothing are not sent");
            Ok("Qui est là ?".to_string())
        });
        let done = translate(&cues, language("fr").expect("offered"), &mut model, |share| told.push(share))
            .await
            .expect("translated");
        assert_eq!(done.cues[..2], cues[..2]);
        assert_eq!(done.cues[2].text, "Qui est là\u{a0}?");
        assert_eq!(told.len(), 3);
        assert_eq!(told.last(), Some(&1.0));
    }

    #[tokio::test]
    async fn a_subtitle_already_in_the_language_asked_for_is_noticed() {
        let cues: Vec<Cue> = (0..10u64).map(|at| cue(at * 2_000, at * 2_000 + 1_000, &format!("Phrase numéro {at}."))).collect();
        let done = into_french(&cues, |_, messages| -> Result<String, ()> { Ok(asked(messages)) }).await.expect("translated");
        assert_eq!(done.unchanged, 10);
        assert!(done.was_already_there());
        let half = into_french(&cues, |turn, messages| -> Result<String, ()> {
            Ok(if turn % 2 == 0 { asked(messages) } else { "Autre chose.".to_string() })
        })
        .await
        .expect("translated");
        assert!(!half.was_already_there());
    }

    #[tokio::test]
    async fn a_failure_of_the_model_is_the_failure_of_the_whole_subtitle() {
        let failed = into_french(&[cue(0, 1_000, "Hello.")], |_, _| Err::<String, _>("broken")).await;
        assert_eq!(failed, Err("broken"));
    }
}
