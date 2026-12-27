//! The languages subtitles are translated into.
//!
//! The ones the interface names, which the models all know: the model is told
//! the language by its English name, and the server keeps its two letters.

/// A language subtitles can be translated into.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Language {
    /// The two letters it is kept and asked for by.
    pub code: &'static str,
    /// What the model is told.
    pub name: &'static str,
}

const LANGUAGES: [Language; 26] = [
    Language { code: "ar", name: "Arabic" },
    Language { code: "cs", name: "Czech" },
    Language { code: "da", name: "Danish" },
    Language { code: "de", name: "German" },
    Language { code: "el", name: "Greek" },
    Language { code: "en", name: "English" },
    Language { code: "es", name: "Spanish" },
    Language { code: "fi", name: "Finnish" },
    Language { code: "fr", name: "French" },
    Language { code: "he", name: "Hebrew" },
    Language { code: "hi", name: "Hindi" },
    Language { code: "hu", name: "Hungarian" },
    Language { code: "it", name: "Italian" },
    Language { code: "ja", name: "Japanese" },
    Language { code: "ko", name: "Korean" },
    Language { code: "nl", name: "Dutch" },
    Language { code: "no", name: "Norwegian" },
    Language { code: "pl", name: "Polish" },
    Language { code: "pt", name: "Portuguese" },
    Language { code: "ru", name: "Russian" },
    Language { code: "sv", name: "Swedish" },
    Language { code: "th", name: "Thai" },
    Language { code: "tr", name: "Turkish" },
    Language { code: "uk", name: "Ukrainian" },
    Language { code: "vi", name: "Vietnamese" },
    Language { code: "zh", name: "Chinese" },
];

/// The language of these two letters, if subtitles can be translated into it.
pub fn language(code: &str) -> Option<Language> {
    LANGUAGES.into_iter().find(|language| language.code == code)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_language_is_known_by_its_two_letters_and_only_by_them() {
        assert_eq!(language("fr").map(|language| language.name), Some("French"));
        assert_eq!(language("fre"), None);
        assert_eq!(language("FR"), None);
        assert_eq!(language(""), None);
        assert!(LANGUAGES.windows(2).all(|pair| pair[0].code < pair[1].code), "in order, each once");
    }
}
