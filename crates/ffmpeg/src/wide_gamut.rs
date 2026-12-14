//! What each way of converting wide gamut colour is told, for each step of
//! brightness a viewer can choose.
//!
//! Three ways convert, and each speaks its own language: the processor's
//! filters take a curve and the brightness standard range white stands for,
//! Vulkan takes a curve and a gamma, and an Intel or AMD card's own filter
//! takes nothing at all, its curve being fixed, so the picture is lifted on
//! the card just before it. The numbers were set on a picture of grey patches
//! of known brightness, from near black to a thousand candelas, so that the
//! three give the same picture at the same step within a few hundredths.
//!
//! What every step keeps: black stays black, a few hundredths above it at the
//! brightest step on a card, and the brightest parts of the picture are
//! compressed rather than cut off.

use melyxar_core::user::WideGamutBrightness;

/// The processor's conversion, by way of light measured in candelas.
///
/// Converted in linear light rather than directly, which is what keeps skin
/// tones from turning grey. The curve keeps everything below the reference
/// white nearly as graded and folds what lies above it into the top of the
/// range; the brighter the step, the lower the brightness given that white.
pub(crate) fn processor_filter(brightness: WideGamutBrightness) -> String {
    let white = match brightness {
        // The reference white of wide gamut films, which is what the standards
        // map to the white of a standard range screen.
        WideGamutBrightness::Low => 203,
        WideGamutBrightness::Standard => 150,
        WideGamutBrightness::Bright => 120,
        WideGamutBrightness::Brighter => 80,
    };
    format!(
        "zscale=transfer=linear:npl={white},format=gbrpf32le,zscale=primaries=bt709,\
         tonemap=tonemap=mobius:param=0.3:desat=0,\
         zscale=transfer=bt709:matrix=bt709:range=limited,format=yuv420p"
    )
}

/// What Vulkan is told about the colours it converts to.
///
/// The curve of the standard for showing wide gamut on a lesser screen; gamma
/// lifts the dark and middle tones above it, the ends staying where they are.
pub(crate) fn vulkan_colours(brightness: WideGamutBrightness) -> String {
    let gamma = match brightness {
        WideGamutBrightness::Low => "",
        WideGamutBrightness::Standard => ":gamma=1.1",
        WideGamutBrightness::Bright => ":gamma=1.2",
        WideGamutBrightness::Brighter => ":gamma=1.3",
    };
    format!(
        "colorspace=bt709:color_primaries=bt709:color_trc=bt709:range=pc:tonemapping=bt.2390{gamma}"
    )
}

/// What lifts the picture on an Intel or AMD card just before its own filter
/// converts it.
///
/// That filter reads nothing it is told about the film or the screen: measured
/// on an Arc A380, the same grey patches came out the same whatever the film
/// said of its brightness, and far too dark in the shadows. Lifted
/// beforehand, while the picture is still wide gamut, the filter then folds
/// what was lifted into the top of the range as it would the brightest parts
/// of any film, so black stays black and nothing is cut off. Jellyfin lifts it
/// the same way, by 16 unless told otherwise, which is the lowest step here.
pub(crate) fn card_lift(brightness: WideGamutBrightness) -> String {
    let lift = match brightness {
        WideGamutBrightness::Low => 16,
        WideGamutBrightness::Standard => 23,
        WideGamutBrightness::Bright => 30,
        WideGamutBrightness::Brighter => 37,
    };
    format!("procamp_vaapi=b={lift}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_step_says_something_different_on_every_way() {
        let steps = WideGamutBrightness::every();
        for way in [processor_filter, vulkan_colours, card_lift] {
            let said: std::collections::BTreeSet<String> = steps.into_iter().map(way).collect();
            assert_eq!(said.len(), steps.len(), "{said:?}");
        }
    }

    #[test]
    fn the_lowest_step_maps_the_reference_white_to_the_screens_white() {
        let low = processor_filter(WideGamutBrightness::Low);
        assert!(low.starts_with("zscale=transfer=linear:npl=203,"), "{low}");
        assert!(!vulkan_colours(WideGamutBrightness::Low).contains("gamma"));
    }
}
