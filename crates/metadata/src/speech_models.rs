//! The models that listen, among which the administrator chooses.
//!
//! Each writes down what is said, and none says when with any exactness: that
//! is the work of one more, the same for all of them, which comes along with
//! whichever is chosen.

use crate::model_files::{Model, ModelFile};

/// Says when each word of a text is said. Made by the authors of Qwen, and
/// published for llama.cpp by whoever taught llama.cpp to run it.
pub const PLACER: ModelFile = ModelFile {
    name: "Qwen3-ForcedAligner-0.6B-Q8_0.gguf",
    url: "https://huggingface.co/linkedlatch/Qwen3-ForcedAligner-0.6B-GGUF/resolve/daf9ca7f817a5588f673d0c57130ff1002da98b7/Qwen3-ForcedAligner-0.6B-Q8_0.gguf",
    bytes: 645_025_216,
    sha256: "c5b48ae7a04b808f7059de128069f0ad40577c724e9f064aa83bbf11bacefd32",
};
/// The part of it that hears.
pub const PLACER_HEARING: ModelFile = ModelFile {
    name: "mmproj-Qwen3-ForcedAligner-0.6B-bf16.gguf",
    url: "https://huggingface.co/linkedlatch/Qwen3-ForcedAligner-0.6B-GGUF/resolve/daf9ca7f817a5588f673d0c57130ff1002da98b7/mmproj-Qwen3-ForcedAligner-0.6B-bf16.gguf",
    bytes: 639_672_832,
    sha256: "88638835f2f97fe800df82401e0145b199fb0884d4d2dc654ae4d3a70d484668",
};

/// The one that hears the most languages, less exact than the others in
/// theirs.
pub const WIDE: &str = "qwen3_asr_1_7b";

/// Every model offered: what writes the words, the part of it that hears, and
/// what says when they are said. From the lightest to the most exact, then the
/// one for the languages the others do not know.
pub const MODELS: [Model; 3] = [
    Model {
        id: "cohere_2_nano",
        files: &[
            ModelFile {
                name: "cohere-transcribe-2.0-nano-Q8_0.gguf",
                url: "https://huggingface.co/ggml-org/cohere-transcribe-2.0-nano-GGUF/resolve/b136349f147af4160b079e667e00601eda37a4a8/cohere-transcribe-2.0-nano-Q8_0.gguf",
                bytes: 89_564_544,
                sha256: "f74c2d3aad7fd4d21a35d4f073c52f773174f23f08e45714310defbc5ca711b7",
            },
            ModelFile {
                name: "mmproj-cohere-transcribe-2.0-nano-Q8_0.gguf",
                url: "https://huggingface.co/ggml-org/cohere-transcribe-2.0-nano-GGUF/resolve/b136349f147af4160b079e667e00601eda37a4a8/mmproj-cohere-transcribe-2.0-nano-Q8_0.gguf",
                bytes: 383_457_888,
                sha256: "8d63b09ac86cea21f190e35a3e7dabd0a1357499590fa9c7984c6e72c51ef90c",
            },
            PLACER,
            PLACER_HEARING,
        ],
    },
    Model {
        id: "cohere_2",
        files: &[
            ModelFile {
                name: "cohere-transcribe-2.0-Q8_0.gguf",
                url: "https://huggingface.co/ggml-org/cohere-transcribe-2.0-GGUF/resolve/b26fe47af11efd31155c56ae45299a56840fcfb8/cohere-transcribe-2.0-Q8_0.gguf",
                bytes: 160_930_880,
                sha256: "5f116bff673ecc27741874ee67d1a21e81afac19ea6bdf0444a49d91dbf1077b",
            },
            ModelFile {
                name: "mmproj-cohere-transcribe-2.0-Q8_0.gguf",
                url: "https://huggingface.co/ggml-org/cohere-transcribe-2.0-GGUF/resolve/b26fe47af11efd31155c56ae45299a56840fcfb8/mmproj-cohere-transcribe-2.0-Q8_0.gguf",
                bytes: 2_105_130_240,
                sha256: "0e454afa0be67a1bd0b9bd9ee04ddd3edaec613a0ba709d0ef9b067000b94a7a",
            },
            PLACER,
            PLACER_HEARING,
        ],
    },
    Model {
        id: WIDE,
        files: &[
            ModelFile {
                name: "Qwen3-ASR-1.7B-Q8_0.gguf",
                url: "https://huggingface.co/ggml-org/Qwen3-ASR-1.7B-GGUF/resolve/3b2c29585c2180452ccb14d3b6b58127f352400d/Qwen3-ASR-1.7B-Q8_0.gguf",
                bytes: 2_165_035_232,
                sha256: "cd5f5ce9d7c9c03ff47d54d7f2726e63a39e61e3001640c5d08b6e4d3aed1e6d",
            },
            ModelFile {
                name: "mmproj-Qwen3-ASR-1.7B-Q8_0.gguf",
                url: "https://huggingface.co/ggml-org/Qwen3-ASR-1.7B-GGUF/resolve/3b2c29585c2180452ccb14d3b6b58127f352400d/mmproj-Qwen3-ASR-1.7B-Q8_0.gguf",
                bytes: 355_709_376,
                sha256: "24eaf9a96fa94fe36ed0c1de68d44cccdb3f2229ee614e5b1b5bab951bc37883",
            },
            PLACER,
            PLACER_HEARING,
        ],
    },
];

/// The models whose listening this one does not do again, itself included:
/// all but the light version of itself. Those of another family hear other
/// languages, and what one of them wrote may be beyond this one.
pub fn as_good_as(model: &Model) -> impl Iterator<Item = &'static str> {
    let lighter = (model.id == "cohere_2").then_some("cohere_2_nano");
    MODELS.iter().map(|other| other.id).filter(move |id| Some(*id) != lighter)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_listening_is_done_again_only_by_a_better_model_of_the_same_family() {
        let good = |id: &str| {
            let model = MODELS.iter().find(|model| model.id == id).expect("offered");
            as_good_as(model).collect::<Vec<_>>()
        };
        assert_eq!(good("cohere_2"), ["cohere_2", WIDE]);
        assert_eq!(good("cohere_2_nano"), ["cohere_2_nano", "cohere_2", WIDE]);
        assert_eq!(good(WIDE).len(), 3);
    }

    #[test]
    fn each_model_has_its_words_its_hearing_and_what_places_them_in_that_order() {
        for model in &MODELS {
            let [words, hearing, placer, placer_hearing] = model.files else { panic!("{} has four files", model.id) };
            assert!(!words.name.starts_with("mmproj") && hearing.name.starts_with("mmproj"), "{}", model.id);
            assert_eq!((placer, placer_hearing), (&PLACER, &PLACER_HEARING), "{}", model.id);
        }
    }
}
