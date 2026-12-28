//! How fast a card takes the grain off, and so which films it keeps up with.
//!
//! The one thing a trial of a fraction of a second says nothing about: a card
//! can take the grain off perfectly and still be too slow to do it while
//! somebody watches. From an integrated chip to a recent card, the speed goes
//! from one to twenty.

use serde::Serialize;

use crate::grain::Effort;

/// The two sizes the pace is measured at, in points: those of a film in 1080
/// lines and of one in 2160.
const MEASURED: [(i32, i32); 2] = [(1920, 1080), (3840, 2160)];

/// The largest picture that costs the filter what one of 1080 lines does, point
/// for point. Past it the filter looks for the motion less finely.
const COSTS_AS_1080_LINES: f64 = 2560.0 * 1600.0;

/// How many pictures a second a card was seen to rebuild with their grain
/// taken off: read, cleaned and written.
///
/// Nought where nothing was measured, which reads as too slow for any film.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct GrainPace {
    /// At 1080 lines, then at 2160.
    pub full: [u32; 2],
    pub light: [u32; 2],
    /// Fully, at 2160 lines, where the colours are converted as well: another
    /// road altogether on some cards, faster or slower.
    pub converting: u32,
}

impl GrainPace {
    /// The heights it is measured at, in the order it keeps them.
    pub(super) const HEIGHTS: [i32; 2] = [MEASURED[0].1, MEASURED[1].1];

    pub(super) fn of(&mut self, effort: Effort) -> &mut [u32; 2] {
        match effort {
            Effort::Full => &mut self.full,
            Effort::Light => &mut self.light,
        }
    }

    /// How much of the card one film takes while it is watched, 1 being all of
    /// it: how long the card spends on each of its pictures, against how long
    /// each is shown. `converts` is whether it converts their colours too.
    /// Nothing when that was never measured.
    pub fn share_taken(
        &self,
        picture: (i32, i32),
        pictures_a_second: f64,
        effort: Effort,
        converts: bool,
    ) -> Option<f64> {
        let points = f64::from(picture.0) * f64::from(picture.1);
        let measured = usize::from(points > COSTS_AS_1080_LINES);
        let (width, height) = MEASURED[measured];
        let seen = match effort {
            Effort::Full => self.full[measured],
            Effort::Light => self.light[measured],
        };
        // How much longer a picture takes with its colours converted, or less,
        // seen at one size and counted at both.
        let converting = match converts {
            true if self.converting == 0 => return None,
            true => f64::from(self.full[1]) / f64::from(self.converting),
            false => 1.0,
        };
        (seen > 0 && points > 0.0).then(|| {
            // What it costs goes with the number of points, but never down to
            // nothing: a small picture still has to be read and written.
            let points = points / (f64::from(width) * f64::from(height));
            pictures_a_second * points.max(SMALLEST_SHARE_OF_POINTS) * converting / f64::from(seen)
        })
    }
}

/// Below this share of the points it was measured at, a picture is counted as
/// costing no less.
const SMALLEST_SHARE_OF_POINTS: f64 = 0.4;

#[cfg(test)]
mod tests {
    use super::*;

    /// About what an Arc A380 was seen to do.
    const PACE: GrainPace = GrainPace {
        full: [80, 30],
        light: [160, 42],
        converting: 25,
    };

    fn share(picture: (i32, i32), rate: f64, effort: Effort) -> f64 {
        PACE.share_taken(picture, rate, effort, false).expect("measured")
    }

    #[test]
    fn a_film_takes_the_time_its_pictures_take_against_the_time_they_are_shown() {
        assert!((share((1920, 1080), 24.0, Effort::Full) - 0.3).abs() < 1e-9);
        assert!((share((3840, 2160), 24.0, Effort::Full) - 0.8).abs() < 1e-9);
        assert!(share((3840, 2160), 50.0, Effort::Full) > 1.0, "too slow for that one");
        assert!(share((3840, 2160), 24.0, Effort::Light) < share((3840, 2160), 24.0, Effort::Full));
    }

    #[test]
    fn a_picture_with_its_bands_cut_off_costs_less_and_a_tiny_one_not_nothing() {
        assert!(share((3840, 1600), 24.0, Effort::Full) < share((3840, 2160), 24.0, Effort::Full));
        assert!((share((640, 360), 24.0, Effort::Full) - 0.12).abs() < 1e-9);
    }

    #[test]
    fn a_picture_between_the_two_is_counted_as_the_smaller_one_is() {
        // At that size the filter still looks for the motion as finely as at
        // 1080 lines, which costs more a point than at 2160.
        let points = 2560.0 * 1440.0 / (1920.0 * 1080.0);
        assert!((share((2560, 1440), 24.0, Effort::Full) - 24.0 * points / 80.0).abs() < 1e-9);
    }

    #[test]
    fn converting_the_colours_as_well_costs_what_it_was_seen_to() {
        let converting = |picture| {
            PACE.share_taken(picture, 24.0, Effort::Full, true).expect("measured")
        };
        assert!((converting((3840, 2160)) - 24.0 / 25.0).abs() < 1e-9);
        let as_much_longer = share((1920, 1080), 24.0, Effort::Full) * 30.0 / 25.0;
        assert!((converting((1920, 1080)) - as_much_longer).abs() < 1e-9);
    }

    #[test]
    fn a_pace_never_measured_is_no_pace_at_all() {
        let never = GrainPace::default();
        let never_converting = GrainPace { converting: 0, ..PACE };
        assert_eq!(never.share_taken((1920, 1080), 24.0, Effort::Full, false), None);
        assert_eq!(never_converting.share_taken((1920, 1080), 24.0, Effort::Full, true), None);
    }
}
