//! Proving how far a card takes the grain off films, and how fast.
//!
//! Apart from the search made as the server starts, and never part of it: it
//! takes seconds a card, most of them spent watching the card at work to tell
//! its pace, and most servers are never asked for it.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use melyxar_core::user::{GrainReduction, WideGamutLevel};
use serde::Serialize;

use super::grain_trials::{grainy_sample, pace_through, takes_grain_off};
use super::search::{made, tried, witnesses, Kept, Trial, THE_FLOOR};
use super::trials::{
    keeps_wide_gamut, looks_right, try_reading, wide_gamut_sample, Sample, TRIAL_HEIGHT,
    WIDE_GAMUT_CODEC,
};
use super::{Card, GrainPace, GrainRecipe, GrainRemoval, Sizing, Treatment};
use crate::grain::Effort;
use crate::ToolPaths;

/// What a film has done to it to take its grain off and nothing more.
const CLEANED: Treatment = Treatment {
    tone_map: None,
    grain: Some((GrainReduction::Normal, Effort::Full)),
    ten_bits: false,
};

/// The pace past which there is no film a card would not keep up with, the
/// fastest showing sixty pictures a second.
const KEEPS_UP_WITH_ANY_FILM: u32 = 70;

/// What came of asking a card about the grain of films.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct GrainSearch {
    /// How it takes it off, when it was proved to.
    pub removal: Option<GrainRemoval>,
    pub trials: Vec<Trial>,
}

impl GrainSearch {
    /// Puts a card that passed its trials through the ones about grain, trying
    /// what its path offers best first and keeping the first way that works.
    ///
    /// `built_with` is what the tool was built with, for the films it can
    /// write to show the card.
    pub async fn run(tools: &ToolPaths, card: &Card, built_with: &BTreeSet<String>) -> Self {
        let mut trials = Vec::new();
        let removal = how_it_takes_the_grain_off(&mut trials, tools, card, built_with).await;
        Self { removal, trials }
    }
}

async fn how_it_takes_the_grain_off(
    trials: &mut Vec<Trial>,
    tools: &ToolPaths,
    card: &Card,
    built_with: &BTreeSet<String>,
) -> Option<GrainRemoval> {
    let ffmpeg = &tools.ffmpeg;
    let floor = card.encoder_for(THE_FLOOR)?;
    let grainy = made(trials, "grainy", grainy_sample(ffmpeg).await)?;
    let wide_gamut = made(trials, "wide_gamut", wide_gamut_sample(ffmpeg).await);
    let wide_gamut = wide_gamut.as_ref();

    for recipe in card.way.driver().grain_recipes(card) {
        let mut trying = Card {
            grain: Some(GrainRemoval::unproved(*recipe)),
            ..card.clone()
        };
        // The sample is in the codec every card reads. Vulkan has not been
        // asked to read anything yet: the processor hands it this one.
        let reads = trying.reads_for(THE_FLOOR, &CLEANED);
        let cleaned = takes_grain_off(
            ffmpeg,
            trying.opening_arguments(reads, &CLEANED),
            floor,
            grainy.path(),
            &trying.filters_for(None, &CLEANED, reads).join(","),
        )
        .await;
        if !tried(trials, "take_the_grain_off", card, cleaned) {
            continue;
        }

        let read_by_vulkan = match recipe {
            GrainRecipe::WhereItIs => BTreeSet::new(),
            GrainRecipe::ThroughVulkan => {
                let witnesses = witnesses(trials, ffmpeg, card, built_with, wide_gamut).await;
                what_vulkan_reads(trials, ffmpeg, &trying, floor, &witnesses).await
            }
        };
        if let Some(grain) = &mut trying.grain {
            grain.read_by_vulkan = read_by_vulkan;
        }
        let in_ten_bits = cleans_ten_bits(trials, tools, &trying, wide_gamut).await;
        let before_converting =
            cleans_before_converting(trials, ffmpeg, &trying, floor, wide_gamut).await;
        if let Some(grain) = &mut trying.grain {
            grain.in_ten_bits = in_ten_bits;
            grain.before_converting = before_converting;
        }
        let pace = how_fast_it_cleans(trials, ffmpeg, &trying, floor, wide_gamut).await;
        return trying.grain.map(|grain| GrainRemoval { pace, ..grain });
    }
    None
}

/// The codecs Vulkan reads on this card for the filter that then takes the
/// grain off.
async fn what_vulkan_reads(
    trials: &mut Vec<Trial>,
    ffmpeg: &Path,
    trying: &Card,
    floor: &str,
    witnesses: &BTreeMap<&'static str, Kept<'_>>,
) -> BTreeSet<String> {
    let mut reads = BTreeSet::new();
    for (codec, witness) in witnesses {
        let read = try_reading(
            ffmpeg,
            trying.opening_arguments(true, &CLEANED),
            floor,
            witness.path(),
            &trying.filters_for(None, &CLEANED, true).join(","),
        )
        .await;
        if tried(trials, format!("read_{codec}_through_vulkan"), trying, read) {
            reads.insert((*codec).to_string());
        }
    }
    reads
}

/// Whether a film keeping its wide gamut colour can have its grain taken off,
/// in any of the codecs the card writes such a film in.
async fn cleans_ten_bits(
    trials: &mut Vec<Trial>,
    tools: &ToolPaths,
    trying: &Card,
    wide_gamut: Option<&Sample>,
) -> bool {
    let encoder = trying
        .ten_bit_encoders
        .iter()
        .find_map(|codec| trying.encoder_for(codec));
    let (Some(sample), Some(encoder)) = (wide_gamut, encoder) else {
        return false;
    };
    let treatment = Treatment {
        ten_bits: true,
        ..CLEANED
    };
    let reads = trying.reads_for(WIDE_GAMUT_CODEC, &treatment);
    let kept = keeps_wide_gamut(
        tools,
        trying.opening_arguments(reads, &treatment),
        encoder,
        sample.path(),
        &trying.filters_for(Some(TRIAL_HEIGHT), &treatment, reads).join(","),
    )
    .await;
    tried(trials, "take_the_grain_off_wide_gamut", trying, kept)
}

/// Whether the grain can be taken off a film whose colours the card then
/// converts. Not asked of the one pairing no chain is written for: the card's
/// own conversion of a picture that came down on the way to it.
async fn cleans_before_converting(
    trials: &mut Vec<Trial>,
    ffmpeg: &Path,
    trying: &Card,
    floor: &str,
    wide_gamut: Option<&Sample>,
) -> bool {
    let (Some(sample), Some(conversion), Some(grain)) =
        (wide_gamut, trying.tone_mapping, &trying.grain)
    else {
        return false;
    };
    if conversion.fed_by_the_cards_own_reader() && grain.recipe == GrainRecipe::ThroughVulkan {
        return false;
    }
    let treatment = Treatment {
        tone_map: Some(WideGamutLevel::default()),
        ..CLEANED
    };
    let reads = trying.reads_for(WIDE_GAMUT_CODEC, &treatment);
    let looks = looks_right(
        ffmpeg,
        trying.opening_arguments(reads, &treatment),
        floor,
        sample.path(),
        &trying.filters_for(Some(TRIAL_HEIGHT), &treatment, reads).join(","),
    )
    .await;
    tried(trials, "take_the_grain_off_before_converting", trying, looks)
}

/// How many pictures a second the card cleans, at the sizes that count: left
/// in ten bits where it was proved to, which is the most there is to carry, and
/// once with their colours converted.
///
/// The lighter work is only timed where the full one would not keep up with
/// every film there is.
async fn how_fast_it_cleans(
    trials: &mut Vec<Trial>,
    ffmpeg: &Path,
    trying: &Card,
    floor: &str,
    wide_gamut: Option<&Sample>,
) -> GrainPace {
    let mut pace = GrainPace::default();
    let (Some(sample), Some(grain)) = (wide_gamut, trying.grain.as_ref()) else {
        return pace;
    };
    let ten_bits = trying
        .ten_bit_encoders
        .iter()
        .find_map(|codec| trying.encoder_for(codec))
        .filter(|_| grain.in_ten_bits);

    for (at, height) in GrainPace::HEIGHTS.into_iter().enumerate() {
        for effort in [Effort::Full, Effort::Light] {
            let treatment = Treatment {
                tone_map: None,
                grain: Some((GrainReduction::Normal, effort)),
                ten_bits: ten_bits.is_some(),
            };
            let what = match effort {
                Effort::Full => "pace_of_taking_the_grain_off",
                Effort::Light => "pace_of_taking_the_grain_off_lightly",
            };
            let encoder = ten_bits.unwrap_or(floor);
            let (seen, outcome) =
                pictures_a_second(ffmpeg, trying, encoder, sample, height, &treatment).await;
            tried(trials, what, trying, outcome);
            pace.of(effort)[at] = seen;
            if seen >= KEEPS_UP_WITH_ANY_FILM {
                break;
            }
        }
    }
    if grain.before_converting {
        let treatment = Treatment {
            tone_map: Some(WideGamutLevel::default()),
            ..CLEANED
        };
        let [_, tallest] = GrainPace::HEIGHTS;
        let (seen, outcome) =
            pictures_a_second(ffmpeg, trying, floor, sample, tallest, &treatment).await;
        tried(trials, "pace_of_taking_the_grain_off_and_converting", trying, outcome);
        pace.converting = seen;
    }
    pace
}

/// One pace, at one height, and what to write down of it: nought when the chain
/// did not run, and rounded down, since a card is never said to go faster than
/// it was seen to.
async fn pictures_a_second(
    ffmpeg: &Path,
    trying: &Card,
    encoder: &str,
    sample: &Sample,
    height: i32,
    treatment: &Treatment,
) -> (u32, (bool, String)) {
    let reads = trying.reads_for(WIDE_GAMUT_CODEC, treatment);
    let seen = pace_through(
        ffmpeg,
        trying.opening_arguments(reads, treatment),
        encoder,
        sample.path(),
        &trying.filters_for(Sizing::from(Some(height)), treatment, reads).join(","),
    )
    .await;
    match seen {
        Ok(seen) => {
            (seen as u32, (true, format!("{seen:.0} pictures a second at {height} lines")))
        }
        Err(said) => (0, (false, said)),
    }
}
