//! Who takes the grain off a film: the card, worked as hard as it keeps up
//! with, the processor for a film small enough, or nobody.
//!
//! A card can take the grain off perfectly and be too slow to do it while
//! somebody watches, and two films at once can stop both. So the pace each
//! card was seen to keep at start-up is set against what the film asks, and
//! against what the films already being watched take.

use melyxar_core::media::VideoDetails;
use melyxar_core::user::GrainReduction;
use melyxar_ffmpeg::{Card, Degrain, Effort, Treatment};
use melyxar_playback::decision::GrainStays;

/// How the grain of one film is taken off.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GrainWork {
    pub by: Degrain,
    /// The height the picture is cleaned at, when it is not the film's own.
    pub height: Option<i32>,
    /// Whether that is less than was asked, for the work to keep up.
    pub made_smaller: bool,
    /// How much of the card it takes, 1 being all of it. Nothing for the
    /// processor, whose pace is nobody's to promise.
    pub share: f64,
}

impl GrainWork {
    /// Who does it, as a page and the journal name it: `card`, `card_lightly`
    /// or `processor`.
    pub fn done_by(&self) -> &'static str {
        match self.by {
            Degrain::OnTheCard(_, Effort::Full) => "card",
            Degrain::OnTheCard(_, Effort::Light) => "card_lightly",
            Degrain::OnTheProcessor(_) => "processor",
        }
    }
}

/// How much of a card the films together may take: what is left is for all
/// that is not counted, a busier scene, another conversion, another program.
const MOST_TAKEN: f64 = 1.0 / 1.15;

/// The tallest picture anything is cleaned at when its own size is too much,
/// and the tallest the processor cleans at all.
///
/// Never less: a picture with its grain is worth more than a smaller one
/// without. And a taller film read, brought down and cleaned by the processor
/// alone is one nobody can watch.
const STILL_WORTH_IT: i32 = 1080;

/// The pictures a second counted for a film that does not say how many it
/// shows: no fewer than most.
const RATE_WHEN_UNREAD: f64 = 30.0;

/// Who takes this much of the grain off a film, or why nobody does.
///
/// `treatment` is everything else done to the picture, `asked_height` what
/// the viewer holds it to, and `taken` how much of the card the films being
/// watched already take.
pub(crate) fn who_takes_it_off(
    reduction: GrainReduction,
    film: &VideoDetails,
    card: Option<&Card>,
    treatment: &Treatment,
    asked_height: Option<i32>,
    taken: f64,
) -> Result<GrainWork, GrainStays> {
    let own_height = film.visible_height();
    let height = asked_height.unwrap_or(own_height).min(own_height);
    let rate = film
        .frame_rate
        .filter(|rate| *rate > 0.0)
        .unwrap_or(RATE_WHEN_UNREAD);

    if let Some(card) = card.filter(|card| card.takes_the_grain_off(treatment)) {
        let smaller = (height > STILL_WORTH_IT && card.can_scale).then_some(STILL_WORTH_IT);
        // The film at its own size first, worked at fully, then lightly, and
        // only then smaller: what the lighter work leaves out is hardly seen,
        // which cannot be said of half the picture.
        let ways = [Some(height), smaller].into_iter().flatten().flat_map(|height| {
            [Effort::Full, Effort::Light].map(|effort| (height, effort))
        });
        let kept_up_with: Vec<GrainWork> = ways
            .filter_map(|(height, effort)| {
                let picture = (width_at(film, height), height);
                let pace = card.grain.as_ref()?.pace;
                let share = pace.share_taken(picture, rate, effort, treatment.tone_map.is_some())?;
                (share <= MOST_TAKEN).then_some(GrainWork {
                    by: Degrain::OnTheCard(reduction, effort),
                    height: (height < own_height).then_some(height),
                    made_smaller: Some(height) == smaller,
                    share,
                })
            })
            .collect();
        if let Some(work) = kept_up_with.iter().find(|work| work.share + taken <= MOST_TAKEN) {
            return Ok(*work);
        }
        if !kept_up_with.is_empty() {
            return Err(GrainStays::TakenByOtherFilms);
        }
    }

    // The processor has to read the film to clean it. That is nothing new to
    // it without a card; with one, it is work the card was sparing it.
    let tallest = match card {
        Some(_) => own_height,
        None => height,
    };
    match tallest <= STILL_WORTH_IT {
        true => Ok(GrainWork {
            by: Degrain::OnTheProcessor(reduction),
            height: (height < own_height).then_some(height),
            made_smaller: false,
            share: 0.0,
        }),
        false => Err(GrainStays::NothingTakesItOff),
    }
}

/// How wide the picture of a film is once made this tall.
fn width_at(film: &VideoDetails, height: i32) -> i32 {
    let (width, own_height) = (i64::from(film.visible_width()), i64::from(film.visible_height()));
    i32::try_from(width * i64::from(height) / own_height.max(1)).unwrap_or(i32::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;
    use melyxar_core::media::ColorInfo;
    use melyxar_ffmpeg::{GrainPace, GrainRecipe, GrainRemoval};

    fn film(width: i32, height: i32, rate: f64) -> VideoDetails {
        VideoDetails {
            codec: "hevc".to_string(),
            profile: None,
            level: None,
            width,
            height,
            margins: None,
            aspect_ratio: None,
            is_interlaced: false,
            frame_rate: Some(rate),
            bitrate: None,
            pixel_format: None,
            reference_frames: None,
            color: ColorInfo::default(),
            hdr: None,
            asks_for_grain: None,
        }
    }

    /// A card seen to clean that many pictures a second, at 1080 lines and at
    /// 2160, fully then lightly.
    fn card(full: [u32; 2], light: [u32; 2]) -> Card {
        Card {
            way: melyxar_ffmpeg::CardPath::Vaapi,
            key: "a card".to_string(),
            name: "a card".to_string(),
            device: std::path::PathBuf::from("/dev/dri/renderD128"),
            address: "/dev/dri/renderD128".to_string(),
            encoders: Default::default(),
            decoders: Default::default(),
            can_scale: true,
            tone_mapping: None,
            picture_subtitle_layout: None,
            ten_bit_encoders: Default::default(),
            grain: Some(GrainRemoval {
                recipe: GrainRecipe::WhereItIs,
                in_ten_bits: true,
                before_converting: true,
                read_by_vulkan: Default::default(),
                pace: GrainPace { full, light, converting: full[1] },
            }),
        }
    }

    fn work(film: &VideoDetails, card: Option<&Card>, taken: f64) -> Result<GrainWork, GrainStays> {
        who_takes_it_off(GrainReduction::Normal, film, card, &Treatment::default(), None, taken)
    }

    fn on_the_card(effort: Effort) -> Degrain {
        Degrain::OnTheCard(GrainReduction::Normal, effort)
    }

    #[test]
    fn a_card_that_keeps_up_works_fully_at_the_size_of_the_film() {
        let fast = card([80, 30], [160, 42]);
        for film in [film(1920, 1080, 24.0), film(3840, 2160, 24.0)] {
            let work = work(&film, Some(&fast), 0.0).expect("taken off");
            assert_eq!(work.by, on_the_card(Effort::Full));
            assert_eq!(work.height, None);
        }
    }

    #[test]
    fn a_slower_one_works_lightly_before_the_picture_is_made_smaller() {
        // Thirty pictures a second at that size leaves no room for a film
        // that shows as many, and the lighter work does.
        let fast = card([80, 30], [160, 42]);
        let lively = work(&film(3840, 2160, 30.0), Some(&fast), 0.0).expect("taken off");
        assert_eq!((lively.by, lively.height), (on_the_card(Effort::Light), None));

        let modest = card([40, 12], [80, 20]);
        let smaller = work(&film(3840, 2160, 24.0), Some(&modest), 0.0).expect("taken off");
        assert_eq!((smaller.by, smaller.height), (on_the_card(Effort::Full), Some(1080)));
        assert!(smaller.made_smaller && !lively.made_smaller);

        // A picture with its black bands cut off has fewer points to it.
        let wide = work(&film(3840, 1600, 30.0), Some(&fast), 0.0).expect("taken off");
        assert_eq!((wide.by, wide.height), (on_the_card(Effort::Full), None));
    }

    #[test]
    fn a_card_too_slow_for_any_of_it_leaves_a_small_film_to_the_processor() {
        let slow = card([10, 3], [20, 5]);
        let small = work(&film(1920, 1080, 24.0), Some(&slow), 0.0).expect("taken off");
        assert_eq!(small.by, Degrain::OnTheProcessor(GrainReduction::Normal));
        assert_eq!(small.height, None);

        // And a tall one alone: the processor would show it as a slideshow.
        for card in [Some(&slow), None] {
            assert_eq!(
                work(&film(3840, 2160, 24.0), card, 0.0),
                Err(GrainStays::NothingTakesItOff)
            );
        }
        // Unless it is asked small and the processor reads it anyway.
        let asked_small = |card| {
            who_takes_it_off(
                GrainReduction::Light,
                &film(3840, 2160, 24.0),
                card,
                &Treatment::default(),
                Some(720),
                0.0,
            )
        };
        let asked = asked_small(None).expect("taken off");
        assert_eq!(asked.by, Degrain::OnTheProcessor(GrainReduction::Light));
        assert_eq!(asked.height, Some(720));
        assert_eq!(asked_small(Some(&card([0, 0], [0, 0]))), Err(GrainStays::NothingTakesItOff));
    }

    #[test]
    fn one_film_more_than_the_card_carries_keeps_its_grain() {
        let fast = card([80, 30], [160, 42]);
        let tall = film(3840, 2160, 24.0);
        let first = work(&tall, Some(&fast), 0.0).expect("taken off");
        assert!(first.share > 0.75 && first.share < MOST_TAKEN, "{}", first.share);

        // Beside a tall one there is no room for another, tall or not, and
        // the first is left to play smoothly.
        assert_eq!(work(&tall, Some(&fast), first.share), Err(GrainStays::TakenByOtherFilms));

        // Two ordinary ones go together, and the third works lightly.
        let small = film(1920, 1080, 24.0);
        let one = work(&small, Some(&fast), 0.0).expect("taken off");
        let two = work(&small, Some(&fast), one.share).expect("taken off");
        assert_eq!(two.by, on_the_card(Effort::Full));
        let three = work(&small, Some(&fast), one.share + two.share).expect("taken off");
        assert_eq!(three.by, on_the_card(Effort::Light));
    }

    #[test]
    fn a_card_never_proved_to_do_it_along_with_the_rest_is_not_counted_on() {
        let mut half = card([80, 30], [160, 42]);
        if let Some(grain) = &mut half.grain {
            grain.before_converting = false;
        }
        let converted = Treatment::converted(Default::default());
        let work = who_takes_it_off(
            GrainReduction::Normal,
            &film(1920, 1080, 24.0),
            Some(&half),
            &converted,
            None,
            0.0,
        )
        .expect("taken off");
        assert_eq!(work.by, Degrain::OnTheProcessor(GrainReduction::Normal));
    }
}
