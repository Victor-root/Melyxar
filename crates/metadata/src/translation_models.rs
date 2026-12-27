//! The models that translate, among which the administrator chooses.
//!
//! Both are of one family, Tencent's Hy-MT3: the same languages, asked the
//! same way, one heavier and more exact than the other.

use crate::model_files::Model;

/// Every model offered, from the lightest to the most exact.
pub const MODELS: [Model; 2] = [
    Model {
        id: "hy_mt3_1_8b",
        file: "Hy-MT3-1.8B-Q8_0.gguf",
        url: "https://huggingface.co/tencent/Hy-MT3-1.8B-GGUF/resolve/02969629feae5b30a9c084179517a5de188f8862/Hy-MT3-1.8B-Q8_0.gguf",
        bytes: 1_908_528_448,
        sha256: "03e246991a57d31fe01ac203331e032eabd327ffd0098e570411b811f6119af8",
    },
    Model {
        id: "hy_mt3_7b",
        file: "Hy-MT3-7B-Q4_K_M.gguf",
        url: "https://huggingface.co/tencent/Hy-MT3-7B-GGUF/resolve/4447cb3fa166b0a9b7219fe942a7fa979ac46423/Hy-MT3-7B-Q4_K_M.gguf",
        bytes: 5_145_531_232,
        sha256: "e08a5098918c6615e1a84fbe714637237bfdc832e17761bdde4bb65878eb17c9",
    },
];

/// The model called by this word, if the server offers one.
pub fn model(id: &str) -> Option<&'static Model> {
    MODELS.iter().find(|model| model.id == id)
}

/// The models whose translations are as good as those of this one, itself
/// included: what one of them translated is not done again.
pub fn as_good_as(model: &Model) -> impl Iterator<Item = &'static str> {
    MODELS.iter().skip_while(move |other| other.id != model.id).map(|other| other.id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_models_offered_are_found_by_their_word_and_pinned_to_a_revision() {
        for model in &MODELS {
            assert_eq!(super::model(model.id), Some(model));
            assert!(model.url.ends_with(model.file) && !model.url.contains("/main/"), "{}", model.url);
            assert_eq!(model.sha256.len(), 64, "{}", model.id);
        }
        assert_eq!(super::model("everything"), None);
    }

    #[test]
    fn what_a_heavier_model_translated_is_good_enough_for_a_lighter_one() {
        let [light, heavy] = &MODELS;
        assert_eq!(as_good_as(light).collect::<Vec<_>>(), [light.id, heavy.id]);
        assert_eq!(as_good_as(heavy).collect::<Vec<_>>(), [heavy.id]);
    }
}
