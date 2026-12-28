//! What each way of taking the grain off a film is told, for each step a
//! viewer can choose.
//!
//! On a card it is ffmpeg-melyxar's own filter, which measures the grain in
//! the film itself, one brightness at a time: a step only says how hard to
//! lean on that measure. On the processor it is `hqdn3d`, the one filter it
//! runs while somebody watches. That one knows nothing of the film, and leaves
//! more of the grain or blurs more of the picture: it is there for a machine
//! no card of which can do better.
//!
//! The numbers of both were set on clean films a known grain had been added
//! to, comparing what came out with the film before the grain, and looked at
//! on real ones.

use melyxar_core::user::GrainReduction;
use serde::Serialize;

/// How much work a card puts into a picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Effort {
    /// The two pictures before and the two after are compared.
    Full,
    /// One each way, and tiles that overlap less: up to twice as fast, for a
    /// loss measured at half a decibel at most on films as grainy as they
    /// come.
    Light,
}

/// Who takes the grain off, and how much of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Degrain {
    /// The card, where the picture is.
    OnTheCard(GrainReduction, Effort),
    /// The processor, before the picture is handed up to a card or written.
    OnTheProcessor(GrainReduction),
}

/// How hard the card's filter leans on the grain it measured: 1 takes about
/// all of it.
fn strength(reduction: GrainReduction) -> &'static str {
    match reduction {
        GrainReduction::Off => "0",
        GrainReduction::Light => "0.8",
        GrainReduction::Normal => "1.1",
        GrainReduction::Strong => "1.4",
    }
}

/// The card's filter, the picture coming out of it in `layout`, or in the one
/// it came in without one.
pub(crate) fn card_filter(reduction: GrainReduction, effort: Effort, layout: Option<&str>) -> String {
    let strength = strength(reduction);
    let quality = match effort {
        Effort::Full => "full",
        Effort::Light => "light",
    };
    let layout = layout.map(|layout| format!(":format={layout}")).unwrap_or_default();
    format!("degrain_vulkan=strength={strength}:quality={quality}{layout}")
}

/// The processor's filter: how much brightness and colour are smoothed within
/// a picture, then from one to the next.
pub(crate) fn processor_filter(reduction: GrainReduction) -> &'static str {
    match reduction {
        GrainReduction::Off => "null",
        GrainReduction::Light => "hqdn3d=3:2.5:6:5",
        GrainReduction::Normal => "hqdn3d=5:4:9:7",
        GrainReduction::Strong => "hqdn3d=10:8:15:11",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_step_says_something_different_on_both() {
        let steps = GrainReduction::every();
        let said: std::collections::BTreeSet<String> = steps
            .iter()
            .map(|step| card_filter(*step, Effort::Full, None))
            .collect();
        assert_eq!(said.len(), steps.len(), "{said:?}");
        let said: std::collections::BTreeSet<&str> =
            steps.iter().map(|step| processor_filter(*step)).collect();
        assert_eq!(said.len(), steps.len(), "{said:?}");
    }

    #[test]
    fn the_cards_filter_is_told_the_layout_only_when_it_changes() {
        assert_eq!(
            card_filter(GrainReduction::Normal, Effort::Full, None),
            "degrain_vulkan=strength=1.1:quality=full"
        );
        assert_eq!(
            card_filter(GrainReduction::Strong, Effort::Light, Some("p010")),
            "degrain_vulkan=strength=1.4:quality=light:format=p010"
        );
    }
}
