//! What each way of converting wide gamut colour is told, for each point of
//! the scale of brightness a viewer can choose.
//!
//! Three ways convert, and each speaks its own language: the processor's
//! filters take a curve and the brightness standard range white stands for,
//! Vulkan takes a curve and a gamma, and an Intel or AMD card's own filter
//! takes nothing at all, its curve being fixed, so the picture is lifted on
//! the card just before it. The numbers were set on a picture of grey patches
//! of known brightness, from near black to a thousand candelas, so that the
//! three bring the dark tones to the same place at each point, within a few
//! hundredths.
//!
//! What every point keeps: the brightest parts of the picture are compressed
//! rather than cut off. Black stays black on Vulkan and on the processor; on
//! a card it lifts a little from the sixth point up, to fourteen hundredths
//! at the tenth.

use melyxar_core::user::WideGamutLevel;

/// One row per point of the scale, the lowest first.
fn at(level: WideGamutLevel, table: &[u16; 10]) -> u16 {
    table[(level.get() - WideGamutLevel::LOWEST) as usize]
}

/// The brightness, in candelas, the processor's curve gives the white of a
/// standard range screen. 203 at the second point is the reference white of
/// wide gamut films, which is what the standards map to that white.
const PROCESSOR_WHITE: [u16; 10] = [330, 203, 150, 120, 80, 58, 44, 34, 27, 20];

/// Vulkan's gamma, in hundredths: lifts the dark and middle tones above the
/// standard curve, the ends staying where they are.
const VULKAN_GAMMA: [u16; 10] = [90, 100, 110, 120, 130, 140, 150, 170, 190, 220];

/// How far an Intel or AMD card lifts the picture before its own filter.
const CARD_LIFT: [u16; 10] = [9, 16, 23, 30, 37, 42, 48, 54, 58, 62];

/// What forgets the screen the film was graded on, once it is converted.
///
/// The tool carries the film's mastering display and light level from the
/// input to the output whatever the filters did, and wrote them into every
/// converted film, in its header and in every picture: a picture of standard
/// range announcing a wide gamut screen of four thousand candelas. A browser
/// pays it no mind; a television can take it as wide gamut and show it so,
/// or not, from one moment to the next. Said once, after every conversion.
pub(crate) const FORGETS_THE_FILMS_SCREEN: &str =
    "sidedata=mode=delete:type=MASTERING_DISPLAY_METADATA,\
     sidedata=mode=delete:type=CONTENT_LIGHT_LEVEL";

/// The processor's conversion, by way of light measured in candelas.
///
/// Converted in linear light rather than directly, which is what keeps skin
/// tones from turning grey. The curve keeps everything below the reference
/// white nearly as graded and folds what lies above it into the top of the
/// range; the brighter the point, the lower the brightness given that white.
pub(crate) fn processor_filter(level: WideGamutLevel) -> String {
    let white = at(level, &PROCESSOR_WHITE);
    format!(
        "zscale=transfer=linear:npl={white},format=gbrpf32le,zscale=primaries=bt709,\
         tonemap=tonemap=mobius:param=0.3:desat=0,\
         zscale=transfer=bt709:matrix=bt709:range=limited,format=yuv420p,\
         {FORGETS_THE_FILMS_SCREEN}"
    )
}

/// What Vulkan is told about the colours it converts to: the curve of the
/// standard for showing wide gamut on a lesser screen, and the gamma of the
/// point, said only when it moves anything.
pub(crate) fn vulkan_colours(level: WideGamutLevel) -> String {
    let gamma = match at(level, &VULKAN_GAMMA) {
        100 => String::new(),
        hundredths => format!(":gamma={}", f64::from(hundredths) / 100.0),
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
/// of any film, so nothing is cut off. Jellyfin lifts it the same way, by 16
/// unless told otherwise, which is the second point here.
pub(crate) fn card_lift(level: WideGamutLevel) -> String {
    format!("procamp_vaapi=b={}", at(level, &CARD_LIFT))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn every_level() -> impl Iterator<Item = WideGamutLevel> {
        (WideGamutLevel::LOWEST..=WideGamutLevel::HIGHEST).map(|level| WideGamutLevel::new(i64::from(level)))
    }

    #[test]
    fn every_point_says_something_different_on_every_way() {
        for way in [processor_filter, vulkan_colours, card_lift] {
            let said: std::collections::BTreeSet<String> = every_level().map(way).collect();
            assert_eq!(said.len(), usize::from(WideGamutLevel::HIGHEST), "{said:?}");
        }
    }

    #[test]
    fn every_way_brightens_as_the_point_rises() {
        for table in [&CARD_LIFT, &VULKAN_GAMMA] {
            assert!(table.windows(2).all(|pair| pair[0] < pair[1]), "{table:?}");
        }
        assert!(PROCESSOR_WHITE.windows(2).all(|pair| pair[0] > pair[1]));
    }

    #[test]
    fn the_second_point_maps_the_reference_white_to_the_screens_white() {
        let standards = WideGamutLevel::new(2);
        let filter = processor_filter(standards);
        assert!(filter.starts_with("zscale=transfer=linear:npl=203,"), "{filter}");
        assert!(!vulkan_colours(standards).contains("gamma"));
        assert_eq!(vulkan_colours(WideGamutLevel::new(10)), vulkan_colours(standards) + ":gamma=2.2");
    }
}
