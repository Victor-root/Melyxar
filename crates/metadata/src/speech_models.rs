//! The models that listen, among which the administrator chooses.

use crate::model_files::Model;

/// Every model offered, from the lightest to the most exact.
///
/// All of them hear every language and find which one is spoken, which the
/// versions made for English alone do not. The lightest listed is already
/// good enough for a clear voice; the others are for sound that is not.
pub const MODELS: [Model; 4] = [
    Model {
        id: "small",
        file: "ggml-small.bin",
        url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-small.bin",
        bytes: 487_601_967,
        sha256: "1be3a9b2063867b937e64e2ec7483364a79917e157fa98c5d94b5c1fffea987b",
    },
    Model {
        id: "medium",
        file: "ggml-medium.bin",
        url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-medium.bin",
        bytes: 1_533_763_059,
        sha256: "6c14d5adee5f86394037b4e4e8b59f1673b6cee10e3cf0b11bbdbee79c156208",
    },
    Model {
        id: "large_v3_turbo",
        file: "ggml-large-v3-turbo.bin",
        url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-large-v3-turbo.bin",
        bytes: 1_624_555_275,
        sha256: "1fc70f774d38eb169993ac391eea357ef47c88757ef72ee5943879b7e8e2bc69",
    },
    Model {
        id: "large_v3",
        file: "ggml-large-v3.bin",
        url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-large-v3.bin",
        bytes: 3_095_033_483,
        sha256: "64d182b440b98d5203c4f9bd541544d84c605196c4f7b845dfa11fb23594d1e2",
    },
];

/// The model called by this word, if the server offers one.
pub fn model(id: &str) -> Option<&'static Model> {
    MODELS.iter().find(|model| model.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_models_offered_are_found_by_their_word_and_each_has_an_address() {
        for model in &MODELS {
            assert_eq!(super::model(model.id), Some(model));
            assert!(model.url.starts_with("https://huggingface.co/"));
            assert!(model.url.ends_with(model.file));
            assert_eq!(model.sha256.len(), 64, "{}", model.id);
        }
        assert_eq!(super::model("everything"), None);
    }
}
