//! Which language was spoken, from the words written down.
//!
//! A model asked to write down what it hears does so in the language it hears,
//! and does not say which it was. The words do: a few sentences are enough to
//! tell for sure, and a whole video is far more than that.

use std::collections::HashMap;

use whatlang::{Detector, Lang};

/// How sure it takes to name a language, counted in letters read without a
/// doubt. A name shouted twice is in no language.
const ENOUGH: f64 = 8.0;

/// The languages heard so far, each with how much of it there was.
pub(crate) struct Tongues {
    among: Detector,
    heard: HashMap<Lang, f64>,
    everything: String,
}

impl Tongues {
    pub(crate) fn among(languages: &[Lang]) -> Self {
        Self { among: Detector::with_allowlist(languages.to_vec()), heard: HashMap::new(), everything: String::new() }
    }

    /// Counts what was said in one piece, for as much as it says.
    pub(crate) fn hear(&mut self, text: &str) {
        if let Some((language, sure)) = self.told_from(text) {
            *self.heard.entry(language).or_default() += sure;
        }
        self.everything.push_str(text);
        self.everything.push(' ');
    }

    /// The language most of it was in, in two letters, once there is enough of
    /// it to tell. Everything heard is read once more as one text: pieces of a
    /// few words each say nothing on their own, and a lot together.
    pub(crate) fn most_heard(mut self) -> Option<&'static str> {
        if let Some((language, sure)) = self.told_from(&self.everything) {
            *self.heard.entry(language).or_default() += sure;
        }
        let (language, sure) = self.heard.into_iter().max_by(|a, b| a.1.total_cmp(&b.1))?;
        (sure >= ENOUGH).then(|| code(language)).flatten()
    }

    fn told_from(&self, text: &str) -> Option<(Lang, f64)> {
        let found = self.among.detect(text)?;
        let letters = text.chars().filter(|character| character.is_alphabetic()).count();
        Some((found.lang(), found.confidence() * letters as f64))
    }
}

/// The two letters of a language one of the models knows.
fn code(language: Lang) -> Option<&'static str> {
    Some(match language {
        Lang::Ara => "ar",
        Lang::Ces => "cs",
        Lang::Cmn => "zh",
        Lang::Dan => "da",
        Lang::Deu => "de",
        Lang::Ell => "el",
        Lang::Eng => "en",
        Lang::Fin => "fi",
        Lang::Fra => "fr",
        Lang::Hin => "hi",
        Lang::Hun => "hu",
        Lang::Ind => "id",
        Lang::Ita => "it",
        Lang::Jpn => "ja",
        Lang::Kor => "ko",
        Lang::Mkd => "mk",
        Lang::Nld => "nl",
        Lang::Pes => "fa",
        Lang::Pol => "pl",
        Lang::Por => "pt",
        Lang::Ron => "ro",
        Lang::Rus => "ru",
        Lang::Spa => "es",
        Lang::Swe => "sv",
        Lang::Tgl => "tl",
        Lang::Tha => "th",
        Lang::Tur => "tr",
        Lang::Vie => "vi",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Family;

    fn heard_in(pieces: &[&str]) -> Option<&'static str> {
        let mut tongues = Tongues::among(Family::Cohere.languages());
        pieces.iter().for_each(|text| tongues.hear(text));
        tongues.most_heard()
    }

    #[test]
    fn the_language_is_the_one_most_of_it_was_said_in() {
        let french = "Alors là on arrive devant la maison, et il pleut toujours autant qu'hier soir.";
        let english = "Look at the lake, it is so beautiful this morning, I cannot believe it.";
        assert_eq!(heard_in(&[french, "Wow!", french]), Some("fr"));
        assert_eq!(heard_in(&[english, french, english]), Some("en"));
        assert_eq!(heard_in(&["今日はとても天気がいいですね。みんなで公園に行きましょう。"]), Some("ja"));
    }

    #[test]
    fn pieces_of_a_few_words_say_together_what_none_says_alone() {
        assert_eq!(heard_in(&["On y va ?", "Attends-moi !", "Regarde le chien.", "Il est où, papa ?"]), Some("fr"));
    }

    #[test]
    fn a_name_shouted_twice_is_in_no_language() {
        assert_eq!(heard_in(&["Tommy!", "Tommy!"]), None);
        assert_eq!(heard_in(&[]), None);
    }

    #[test]
    fn every_language_a_model_knows_has_its_two_letters() {
        for family in [Family::Cohere, Family::Qwen] {
            assert!(family.languages().iter().all(|language| code(*language).is_some_and(|code| code.len() == 2)));
        }
    }
}
