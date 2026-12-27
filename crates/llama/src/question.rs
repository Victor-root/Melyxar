//! What the program is asked, and its answers read back.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use hyper::body::Bytes;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::Error;

/// Something asked of the program, ready to be sent.
#[derive(Debug, Clone)]
pub struct Question {
    path: &'static str,
    body: Bytes,
}

impl Question {
    /// A conversation the model is to answer the end of, in `longest` of its
    /// own units at the most.
    pub fn conversation(messages: &impl Serialize, longest: usize) -> Self {
        let body = json!({
            "messages": messages,
            // Always the likeliest word: the same question gets the same
            // answer, and the model invents nothing.
            "temperature": 0,
            "max_tokens": longest,
            "cache_prompt": true,
        });
        Self::of("/v1/chat/completions", &body)
    }

    /// How a text is taken apart into the units of the model.
    pub fn tokens_of(text: &str) -> Self {
        Self::of("/tokenize", &json!({ "content": text, "add_special": false, "parse_special": true }))
    }

    /// What the model makes of a text laid after a sound, unit by unit.
    pub fn reading(sound: &Sound, text: &str) -> Self {
        let content = json!([sound.part(), { "type": "text", "text": text }]);
        Self::of("/embeddings", &json!({ "content": { "content": content } }))
    }

    /// Which of the things the program does is asked for.
    pub fn path(&self) -> &'static str {
        self.path
    }

    /// The question itself, written as JSON.
    pub fn body(&self) -> &Bytes {
        &self.body
    }

    fn of(path: &'static str, body: &Value) -> Self {
        Self { path, body: Bytes::from(body.to_string()) }
    }
}

/// A recording, in the form the program takes one: a file, written as text.
#[derive(Debug, Clone)]
pub struct Sound(String);

impl Sound {
    /// These samples of one voice, `rate` of them a second.
    pub fn of(samples: &[i16], rate: u32) -> Self {
        let bytes = (samples.len() * 2) as u32;
        let mut file = Vec::with_capacity(44 + samples.len() * 2);
        file.extend_from_slice(b"RIFF");
        file.extend_from_slice(&(36 + bytes).to_le_bytes());
        file.extend_from_slice(b"WAVEfmt ");
        file.extend_from_slice(&16u32.to_le_bytes());
        // Plain samples, on one channel, of two bytes each.
        file.extend_from_slice(&1u16.to_le_bytes());
        file.extend_from_slice(&1u16.to_le_bytes());
        file.extend_from_slice(&rate.to_le_bytes());
        file.extend_from_slice(&(rate * 2).to_le_bytes());
        file.extend_from_slice(&2u16.to_le_bytes());
        file.extend_from_slice(&16u16.to_le_bytes());
        file.extend_from_slice(b"data");
        file.extend_from_slice(&bytes.to_le_bytes());
        file.extend(samples.iter().flat_map(|sample| sample.to_le_bytes()));
        Self(STANDARD.encode(file))
    }

    /// The sound as a part of a message.
    pub fn part(&self) -> Value {
        json!({ "type": "input_audio", "input_audio": { "data": self.0, "format": "wav" } })
    }
}

/// What a model answered to a conversation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Said {
    pub text: String,
    /// Whether it was stopped before its end, as one that would have gone on
    /// for ever is.
    pub cut_short: bool,
}

impl Said {
    pub fn read(answer: &[u8]) -> Result<Self, Error> {
        #[derive(Deserialize)]
        struct Completion {
            choices: Vec<Choice>,
        }
        #[derive(Deserialize)]
        struct Choice {
            message: Message,
            finish_reason: Option<String>,
        }
        #[derive(Deserialize)]
        struct Message {
            content: Option<String>,
        }
        let completion: Completion = read(answer)?;
        let choice = completion.choices.into_iter().next();
        Ok(Self {
            cut_short: choice.as_ref().is_some_and(|choice| choice.finish_reason.as_deref() == Some("length")),
            text: choice.and_then(|choice| choice.message.content).unwrap_or_default(),
        })
    }
}

/// The units a text was taken apart into.
pub fn tokens_in(answer: &[u8]) -> Result<Vec<u32>, Error> {
    #[derive(Deserialize)]
    struct Tokens {
        tokens: Vec<u32>,
    }
    Ok(read::<Tokens>(answer)?.tokens)
}

/// What the model made of each unit of the text it read, the last of the text
/// last. There may be more before it, for what stands between the sound and
/// the text.
pub fn rows_in(answer: &[u8]) -> Result<Vec<Vec<f32>>, Error> {
    #[derive(Deserialize)]
    struct Rows {
        embedding: Vec<Vec<f32>>,
    }
    Ok(read::<Vec<Rows>>(answer)?.into_iter().next().map(|rows| rows.embedding).unwrap_or_default())
}

fn read<'a, T: Deserialize<'a>>(answer: &'a [u8]) -> Result<T, Error> {
    serde_json::from_slice(answer).map_err(|error| Error::Refused(format!("an answer that cannot be read: {error}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_conversation_is_asked_for_its_likeliest_end_and_no_longer_than_told() {
        let question = Question::conversation(&[json!({ "role": "user", "content": "Hello" })], 120);
        assert_eq!(question.path, "/v1/chat/completions");
        let body: Value = serde_json::from_slice(&question.body).expect("a body");
        assert_eq!((&body["temperature"], &body["max_tokens"]), (&json!(0), &json!(120)));
        assert_eq!(body["messages"][0]["content"], "Hello");
    }

    #[test]
    fn a_sound_is_a_file_of_plain_samples_of_the_right_length() {
        let sound = Sound::of(&[0, 1, -1, 256], 16_000);
        let part = sound.part();
        assert_eq!(part["type"], "input_audio");
        let file = STANDARD.decode(part["input_audio"]["data"].as_str().expect("text")).expect("a file");
        assert_eq!(file.len(), 44 + 8);
        assert_eq!((&file[..4], &file[8..16], &file[36..40]), (b"RIFF".as_slice(), b"WAVEfmt ".as_slice(), b"data".as_slice()));
        assert_eq!(u32::from_le_bytes(file[4..8].try_into().expect("four")), 36 + 8);
        assert_eq!(u32::from_le_bytes(file[24..28].try_into().expect("four")), 16_000);
        assert_eq!(&file[44..], [0, 0, 1, 0, 255, 255, 0, 1]);
    }

    #[test]
    fn an_answer_says_whether_it_was_cut_short() {
        let whole = br#"{"choices":[{"message":{"content":"Bonjour."},"finish_reason":"stop"}]}"#;
        assert_eq!(Said::read(whole).expect("read"), Said { text: "Bonjour.".into(), cut_short: false });
        let cut = br#"{"choices":[{"message":{"content":"Ah! Ah!"},"finish_reason":"length"}]}"#;
        assert!(Said::read(cut).expect("read").cut_short);
        let nothing = br#"{"choices":[{"message":{"content":null},"finish_reason":"stop"}]}"#;
        assert_eq!(Said::read(nothing).expect("read").text, "");
        assert!(matches!(Said::read(b"<html>"), Err(Error::Refused(_))));
    }

    #[test]
    fn a_reading_gives_a_row_for_each_unit() {
        assert_eq!(tokens_in(br#"{"tokens":[12,151705]}"#).expect("read"), [12, 151_705]);
        let rows = rows_in(br#"[{"index":0,"embedding":[[0.5,-1.0],[2,3]]}]"#).expect("read");
        assert_eq!(rows, [[0.5, -1.0], [2.0, 3.0]]);
        assert!(rows_in(b"[]").expect("read").is_empty());
        assert!(rows_in(br#"{"error":{}}"#).is_err());
    }
}
