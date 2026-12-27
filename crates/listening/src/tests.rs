//! Listening from end to end, the two models stood in for.

use melyxar_subtitling::Word;
use serde_json::{Value, json};

use super::*;
use crate::placing::tests::{an_aligner, believing};
use crate::recording::tests::{recorded, sounding};

/// Stands in for both models: writes down what it is told to, one answer for
/// each question, and places words a quarter of a second each, from the first
/// moment of the piece on.
struct StandIn {
    says: Vec<Option<(&'static str, &'static str)>>,
    places: bool,
    /// How many samples each piece it was given held.
    heard: Vec<usize>,
}

impl StandIn {
    fn saying(says: &[(&'static str, &'static str)]) -> Self {
        Self { says: says.iter().rev().copied().map(Some).collect(), places: true, heard: Vec::new() }
    }
}

impl Models for StandIn {
    type Error = std::io::Error;

    async fn hear(&mut self, question: &Question) -> Result<Option<Vec<u8>>, std::io::Error> {
        let asked: Value = serde_json::from_slice(question.body()).expect("a question");
        let message = asked["messages"].as_array().and_then(|messages| messages.last()).expect("a message");
        let sound = message["content"][0]["input_audio"]["data"].as_str().expect("a sound");
        self.heard.push(sound.len() * 3 / 4 / 2);
        let answer = self.says.pop().ok_or_else(|| std::io::Error::other("one question too many"))?;
        Ok(answer.map(|(text, end)| json!({"choices": [{"message": {"content": text}, "finish_reason": end}]}).to_string().into_bytes()))
    }

    async fn place(&mut self, question: &Question) -> Result<Option<Vec<u8>>, std::io::Error> {
        if !self.places {
            return Ok(None);
        }
        let asked = String::from_utf8_lossy(question.body());
        let words = asked.matches("<timestamp><timestamp>").count();
        let answer = if question.path() == "/tokenize" {
            let tokens = [7, 9, 9].repeat(words);
            json!({ "tokens": tokens })
        } else {
            let mut rows = vec![believing(&[])];
            for word in 0..words {
                rows.extend([believing(&[]), believing(&[(word * 3, 9.0)]), believing(&[(word * 3 + 3, 9.0)])]);
            }
            json!([{ "index": 0, "embedding": rows }])
        };
        Ok(Some(answer.to_string().into_bytes()))
    }
}

async fn heard(samples: &[i16], models: &mut StandIn) -> Result<Heard, std::io::Error> {
    let (_folder, mut recording) = recorded(samples).await;
    listen(&mut recording, Voice::Speaking, Family::Cohere, &an_aligner(), models, |_| {}).await
}

fn said(words: &[Word]) -> Vec<(&str, u64, u64)> {
    words.iter().map(|word| (word.text.as_str(), word.from_ms, word.to_ms)).collect()
}

/// Two pieces: twenty two seconds, a pause, and eighteen more.
fn a_long_recording() -> Vec<i16> {
    let mut samples = sounding(22_000, 5_000);
    samples.extend(sounding(1_000, 20));
    samples.extend(sounding(17_500, 5_000));
    samples
}

#[tokio::test]
async fn each_word_of_each_piece_is_given_its_moment_in_the_recording() {
    let mut models = StandIn::saying(&[("Bonjour tout le monde.", "stop"), ("Il fait très beau aujourd'hui.", "stop")]);
    let mut shares = Vec::new();
    let (_folder, mut recording) = recorded(&a_long_recording()).await;
    let heard = listen(&mut recording, Voice::Speaking, Family::Cohere, &an_aligner(), &mut models, |share| shares.push(share)).await.expect("heard");
    assert_eq!((heard.pieces, heard.lost, heard.unplaced), (2, 0, 0));
    assert_eq!(heard.language, Some("fr"));
    assert_eq!(said(&heard.words)[..2], [("Bonjour", 0, 240), ("tout", 240, 480)]);
    let second = heard.words[4].from_ms;
    assert!((22_000..23_000).contains(&second), "{second}");
    assert_eq!(heard.words[5].from_ms, second + 240);
    assert_eq!(shares.len(), 2);
    assert_eq!(shares.last(), Some(&1.0));
}

#[tokio::test]
async fn an_answer_with_no_end_is_asked_for_again_half_a_piece_at_a_time() {
    let round = "Ah! ".repeat(300);
    let mut models = StandIn::saying(&[
        (Box::leak(round.clone().into_boxed_str()), "length"),
        ("Attendez-moi, je suis là.", "stop"),
        (Box::leak(round.into_boxed_str()), "stop"),
    ]);
    let heard = heard(&sounding(20_000, 5_000), &mut models).await.expect("heard");
    assert_eq!(models.heard.len(), 3);
    assert!(models.heard[1] + models.heard[2] < models.heard[0] + 100, "{:?}", models.heard);
    let words: Vec<&str> = heard.words.iter().map(|word| word.text.as_str()).collect();
    assert_eq!(words, ["Attendez-moi,", "je", "suis", "là.", "Ah!", "Ah!"], "and what still goes round is said twice");
    assert_eq!(heard.pieces, 2);
}

#[tokio::test]
async fn more_words_than_can_be_placed_at_once_are_heard_again_half_a_piece_at_a_time() {
    let hurried: String = (0..250).map(|word| format!("mot{word} ")).collect();
    let mut models = StandIn::saying(&[
        (Box::leak(hurried.into_boxed_str()), "stop"),
        ("Il fait très beau", "stop"),
        ("aujourd'hui.", "stop"),
    ]);
    let heard = heard(&sounding(20_000, 5_000), &mut models).await.expect("heard");
    assert_eq!((models.heard.len(), heard.pieces, heard.unplaced), (3, 2, 0));
    assert_eq!(heard.words.len(), 5);
}

#[tokio::test]
async fn a_piece_too_short_to_cut_keeps_what_was_written_down() {
    let mut models = StandIn::saying(&[("Oh non.", "length")]);
    let heard = heard(&sounding(4_000, 5_000), &mut models).await.expect("heard");
    assert_eq!(heard.words.len(), 2);
}

#[tokio::test]
async fn silence_is_not_listened_to_and_nothing_said_is_nothing_heard() {
    let mut nothing_to_ask = StandIn::saying(&[]);
    assert_eq!(heard(&sounding(20_000, 4), &mut nothing_to_ask).await.expect("heard").words, []);
    let mut says_nothing = StandIn::saying(&[("  ", "stop")]);
    let found = heard(&sounding(20_000, 5_000), &mut says_nothing).await.expect("heard");
    assert_eq!((found.words.len(), found.language, found.pieces), (0, None, 1));
}

#[tokio::test]
async fn a_piece_without_an_answer_is_counted_and_the_rest_is_heard() {
    let mut models = StandIn::saying(&[("", "stop"), ("Il fait très beau aujourd'hui.", "stop")]);
    models.says[1] = None;
    let heard = heard(&a_long_recording(), &mut models).await.expect("heard");
    assert_eq!((heard.pieces, heard.lost), (2, 1));
    assert_eq!(heard.words.len(), 5);
}

#[tokio::test]
async fn words_nobody_could_place_share_the_time_of_their_piece() {
    let mut models = StandIn::saying(&[("Un deux trois.", "stop")]);
    models.places = false;
    let heard = heard(&sounding(12_000, 5_000), &mut models).await.expect("heard");
    assert_eq!(heard.unplaced, 1);
    assert_eq!(said(&heard.words), [("Un", 0, 2_400), ("deux", 2_400, 6_400), ("trois.", 6_400, 12_000)]);
}

#[tokio::test]
async fn a_failure_of_the_models_is_the_failure_of_the_whole() {
    let failed = heard(&sounding(12_000, 5_000), &mut StandIn::saying(&[])).await;
    assert!(failed.is_err_and(|error| error.to_string().contains("too many")));
}

#[test]
fn a_dash_between_two_words_does_not_make_them_one() {
    assert_eq!(words_of("the day the time changes\u{2014}the first").len(), 7);
    assert_eq!(words_of("..."), Vec::<String>::new());
}
