//! Writing a stretch of film down small enough to compare it with another, by
//! its pictures.
//!
//! The sister of `melyxar-sound`, for what the sound cannot tell. The closing
//! titles of a series are often the same pictures every week over different
//! music, and a cartoon's are the same cards over whatever song the episode
//! ended on: listened to, two episodes share nothing at their end, and looked
//! at, they share their whole closing. So the same two ends of each episode
//! are looked at as well as listened to, and asked the same question.
//!
//! Comparing the pictures themselves would not do, for the reason it would not
//! do for sound: the same card encoded twice is never the same pixels twice.
//! What survives is its shape. Each picture is handed over already made tiny,
//! thirty two pixels a side in grey, and written down as sixty three bits
//! saying, for each of its broadest patterns of light and shade, whether the
//! picture holds more of it than of the others. Two pictures of the same card
//! agree on nearly all of them, whatever the encoding did to the details; two
//! different pictures agree on about half, as two coins would.
//!
//! Measured on three seasons of a cartoon read two pictures a second: the same
//! moment of the same titles differs by a handful of bits, rarely more than
//! twenty when the picture moves fast and the two episodes were not read at
//! quite the same instant of it; unrelated pictures differ by twenty six and
//! more. Twenty is where the line is drawn.
//!
//! A picture all of one shade says nothing, exactly like near silence: every
//! black screen agrees with every other, and a fade to black is in every
//! episode ever made. Such pictures never begin a stretch and never end one,
//! though a stretch already under way carries them, since a title sequence
//! that dips to black for a moment is still one title sequence.
//!
//! Nothing here reads a file or launches anything: pictures in, a descriptor
//! out, and two descriptors in, the longest thing they share out.

#![forbid(unsafe_code)]

use std::sync::OnceLock;

use melyxar_core::segments::Stretch;
use melyxar_core::time::Millis;

/// How many pictures of one second of film are looked at, and therefore what
/// the caller has to hand over.
///
/// Two: one is enough for a card that holds still, and a title sequence that
/// moves is read at two moments of every second, so that two episodes read at
/// slightly different instants of it still land on pictures close enough.
pub const PICTURES_A_SECOND: u32 = 2;

/// How wide and how tall each picture is handed over, in grey, one byte a
/// pixel, row after row.
pub const SIDE: usize = 32;

/// How many bytes one picture takes.
pub const A_PICTURE: usize = SIDE * SIDE;

/// How much film one picture stands for.
pub const A_MOMENT: Millis = Millis::new(1_000 / PICTURES_A_SECOND as i64);

/// How many of the broadest patterns, across and down, a picture is written
/// down by. Eight by eight, the first of which is only how bright the picture
/// is overall and is left out: a scene a little darker in one episode than in
/// the other is the same scene.
const PATTERNS: usize = 8;

/// How many bits of the sixty three two pictures may disagree on and still be
/// the same picture (see the module's own words for where this was measured).
const ALIKE_ENOUGH: u32 = 20;

/// How little the shades of a picture may vary before it says nothing: the
/// spread of its pixels, on a scale of 255. A black screen, a fade, a plain
/// card of one colour.
const ALL_ONE_SHADE: f32 = 6.0;

/// How many pictures in a row may disagree inside a stretch already under way
/// before it ends: one second. A title sequence read at two slightly
/// different instants disagrees now and then where it moves fastest.
const A_DISAGREEMENT_AT_MOST: usize = PICTURES_A_SECOND as usize;

/// How dark a pixel is to be black, on a scale of 255, once the picture is
/// made tiny: a line of words on black averages into pixels well above it.
const BLACK: u8 = 30;

/// How much of a picture has to be black for it to be words on black.
///
/// Measured on pictures read the way the server reads them, on a cartoon's
/// closing titles written on black: from 0.76 of black pixels to 0.97, a
/// screen full of names being the least black of them.
const MOSTLY_BLACK: f32 = 0.75;

/// How bright the brightest of what is not black may be, on a scale of 255,
/// for a picture to be words: the ninth tenth of its lit pixels.
///
/// Thin letters made tiny average into greys: 100 to 136 on the same
/// closing titles. A real picture left in the middle of a dark screen keeps
/// its light, 170 on the last shot of an episode closing in on one, which is
/// otherwise as black as a screen of names.
const WORDS_ARE_DIMMER_THAN: u8 = 150;

/// One picture, written down.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Picture {
    bits: u64,
    /// Whether this picture says anything a comparison can use.
    worth_comparing: bool,
    /// Whether it is words on black, the way closing titles are written: as
    /// good as all black, and not all of one shade.
    words_on_black: bool,
}

/// A stretch of film, written down small enough to compare.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Seen {
    pictures: Vec<Picture>,
}

impl Seen {
    /// Looks at pictures handed over one after the other, [`A_PICTURE`] bytes
    /// each, [`PICTURES_A_SECOND`] of them a second of film. A piece left over
    /// at the end that is not a whole picture is no picture.
    pub fn of(grey: &[u8]) -> Self {
        let pictures = grey
            .as_chunks::<A_PICTURE>()
            .0
            .iter()
            .map(|pixels| written_down(pixels))
            .collect();
        Self { pictures }
    }

    pub fn pictures(&self) -> usize {
        self.pictures.len()
    }

    pub fn is_empty(&self) -> bool {
        self.pictures.is_empty()
    }

    /// How far back from `from` the words on black reach, unbroken: the
    /// moment the earliest of them begins, or `from` itself when the picture
    /// just before it is no such thing.
    ///
    /// What closing titles written on black are made of is names, a
    /// different list every week, so the comparison of two episodes finds
    /// only what comes after them, the cards every episode ends on. They are
    /// found again here, by what they look like rather than by what they
    /// share. A black screen is carried, being the pause between two names,
    /// and one second of something else is too; more ends the reach.
    pub fn words_on_black_before(&self, from: Millis) -> Millis {
        let from_picture = (from.get() / A_MOMENT.get()).clamp(0, self.pictures.len() as i64) as usize;
        let mut reached = from_picture;
        let mut something_else = 0;
        for at in (0..from_picture).rev() {
            let picture = self.pictures[at];
            if picture.words_on_black {
                reached = at;
                something_else = 0;
            } else if picture.worth_comparing {
                something_else += 1;
                if something_else > A_DISAGREEMENT_AT_MOST {
                    break;
                }
            }
        }
        moment_of(reached).min(from)
    }
}

/// The longest thing two stretches of film turned out to share.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InCommon {
    first_from: usize,
    second_from: usize,
    pictures: usize,
}

impl InCommon {
    /// Where it sits in the first stretch.
    pub fn in_the_first(self) -> Stretch {
        self.stretch_from(self.first_from)
    }

    /// Where it sits in the second.
    pub fn in_the_second(self) -> Stretch {
        self.stretch_from(self.second_from)
    }

    /// How long the two of them share.
    pub fn length(self) -> Millis {
        Millis::new(self.pictures as i64 * A_MOMENT.get())
    }

    fn stretch_from(self, picture: usize) -> Stretch {
        Stretch {
            start: moment_of(picture),
            end: moment_of(picture + self.pictures),
        }
    }
}

/// Where in the stretch of film a picture stands.
pub fn moment_of(picture: usize) -> Millis {
    Millis::new(picture as i64 * A_MOMENT.get())
}

/// Finds the longest run of pictures two stretches of film share, wherever it
/// sits in either of them.
///
/// Every alignment of the two is tried, for the reason the sound tries them
/// all: what comes before the titles is a different length every week. Four
/// minutes against four minutes at two pictures a second is a quarter of a
/// million comparisons of two numbers, which is nothing.
///
/// Nothing at all means the two share not a single usable picture.
pub fn what_they_have_in_common(first: &Seen, second: &Seen) -> Option<InCommon> {
    let (first, second) = (&first.pictures, &second.pictures);
    let mut best: Option<InCommon> = None;
    for offset in -(second.len() as isize) + 1..first.len() as isize {
        let first_from = offset.max(0) as usize;
        let second_from = (-offset).max(0) as usize;
        let side_by_side = (first.len() - first_from).min(second.len() - second_from);
        let pairs = (0..side_by_side).map(|at| (first[first_from + at], second[second_from + at]));
        if let Some((from, pictures)) = longest_run(pairs)
            && best.is_none_or(|held| pictures > held.pictures)
        {
            best = Some(InCommon {
                first_from: first_from + from,
                second_from: second_from + from,
                pictures,
            });
        }
    }
    best
}

/// The longest run of agreeing pictures along one alignment, as where it
/// starts and how many pictures it covers.
///
/// A run begins and ends on two pictures that agree, carries pictures that
/// say nothing, and survives [`A_DISAGREEMENT_AT_MOST`] pictures in a row that
/// disagree.
fn longest_run(pairs: impl Iterator<Item = (Picture, Picture)>) -> Option<(usize, usize)> {
    let mut best: Option<(usize, usize)> = None;
    let mut under_way: Option<(usize, usize)> = None;
    let mut disagreeing = 0;
    let close = |run: (usize, usize), best: &mut Option<(usize, usize)>| {
        let (from, last) = run;
        let length = last - from + 1;
        if best.is_none_or(|(_, held)| length > held) {
            *best = Some((from, length));
        }
    };
    for (at, (one, other)) in pairs.enumerate() {
        let says_nothing = !one.worth_comparing || !other.worth_comparing;
        let agree = !says_nothing && (one.bits ^ other.bits).count_ones() <= ALIKE_ENOUGH;
        if agree {
            under_way = Some(under_way.map_or((at, at), |(from, _)| (from, at)));
            disagreeing = 0;
        } else if says_nothing {
            continue;
        } else if let Some(run) = under_way {
            disagreeing += 1;
            if disagreeing > A_DISAGREEMENT_AT_MOST {
                close(run, &mut best);
                under_way = None;
                disagreeing = 0;
            }
        }
    }
    if let Some(run) = under_way {
        close(run, &mut best);
    }
    best
}

/// One picture written down: its broadest patterns of light and shade, each
/// set when the picture holds more of it than of the middle one.
fn written_down(pixels: &[u8]) -> Picture {
    let count = pixels.len() as f32;
    let mean = pixels.iter().map(|&value| f32::from(value)).sum::<f32>() / count;
    let spread = (pixels
        .iter()
        .map(|&value| (f32::from(value) - mean).powi(2))
        .sum::<f32>()
        / count)
        .sqrt();

    let cosines = cosines();
    // Down the columns first, then across: the broadest patterns only.
    let mut by_rows = [[0.0f32; SIDE]; PATTERNS];
    for (pattern, row) in by_rows.iter_mut().enumerate() {
        for (column, cell) in row.iter_mut().enumerate() {
            *cell = (0..SIDE)
                .map(|down| cosines[pattern][down] * f32::from(pixels[down * SIDE + column]))
                .sum();
        }
    }
    let mut patterns = [0.0f32; PATTERNS * PATTERNS];
    for down in 0..PATTERNS {
        for across in 0..PATTERNS {
            patterns[down * PATTERNS + across] = (0..SIDE)
                .map(|column| cosines[across][column] * by_rows[down][column])
                .sum();
        }
    }

    // The first is only how bright the picture is overall.
    let kept = &patterns[1..];
    let mut sorted = kept.to_vec();
    sorted.sort_by(f32::total_cmp);
    let middle = sorted[sorted.len() / 2];
    let bits = kept
        .iter()
        .enumerate()
        .filter(|(_, value)| **value > middle)
        .fold(0u64, |bits, (at, _)| bits | (1 << at));

    let worth_comparing = spread >= ALL_ONE_SHADE;
    let mut lit: Vec<u8> = pixels.iter().copied().filter(|&value| value >= BLACK).collect();
    let black = 1.0 - lit.len() as f32 / count;
    lit.sort_unstable();
    let brightest_of_the_lit = lit.get(lit.len() * 9 / 10).copied().unwrap_or(0);
    Picture {
        bits,
        worth_comparing,
        words_on_black: worth_comparing
            && black >= MOSTLY_BLACK
            && brightest_of_the_lit < WORDS_ARE_DIMMER_THAN,
    }
}

/// The cosine of each broad pattern at each pixel along one side, worked out
/// once.
fn cosines() -> &'static [[f32; SIDE]; PATTERNS] {
    static COSINES: OnceLock<[[f32; SIDE]; PATTERNS]> = OnceLock::new();
    COSINES.get_or_init(|| {
        let mut cosines = [[0.0f32; SIDE]; PATTERNS];
        for (pattern, row) in cosines.iter_mut().enumerate() {
            for (pixel, cell) in row.iter_mut().enumerate() {
                *cell = (std::f32::consts::PI * (pixel as f32 + 0.5) * pattern as f32
                    / SIDE as f32)
                    .cos();
            }
        }
        cosines
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Made up pictures, each its own pattern of blocks, so that no two are
    /// alike unless they are the same one.
    struct MadeUpFilm {
        state: u64,
    }

    impl MadeUpFilm {
        fn new(seed: u64) -> Self {
            Self { state: seed }
        }

        fn number(&mut self) -> u64 {
            self.state = self
                .state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            self.state >> 33
        }

        /// One picture of blocks four pixels wide, each its own shade.
        fn picture(&mut self) -> Vec<u8> {
            let shades: Vec<u8> = (0..64).map(|_| (self.number() % 256) as u8).collect();
            (0..A_PICTURE)
                .map(|at| {
                    let (down, across) = (at / SIDE, at % SIDE);
                    shades[(down / 4) * 8 + across / 4]
                })
                .collect()
        }

        fn pictures(&mut self, how_many: usize) -> Vec<Vec<u8>> {
            (0..how_many).map(|_| self.picture()).collect()
        }
    }

    fn joined(parts: &[&[Vec<u8>]]) -> Vec<u8> {
        parts
            .iter()
            .flat_map(|part| part.iter().flatten().copied())
            .collect()
    }

    fn black(how_many: usize) -> Vec<Vec<u8>> {
        vec![vec![3u8; A_PICTURE]; how_many]
    }

    #[test]
    fn titles_shared_at_different_places_are_found_where_each_has_them() {
        let titles = MadeUpFilm::new(7).pictures(60);
        let first = joined(&[
            &MadeUpFilm::new(1).pictures(40),
            &titles,
            &MadeUpFilm::new(2).pictures(100),
        ]);
        let second = joined(&[
            &MadeUpFilm::new(3).pictures(90),
            &titles,
            &MadeUpFilm::new(4).pictures(30),
        ]);

        let shared = what_they_have_in_common(&Seen::of(&first), &Seen::of(&second))
            .expect("the titles are shared");
        assert_eq!(shared.in_the_first().start, Millis::new(20_000));
        assert_eq!(shared.in_the_second().start, Millis::new(45_000));
        assert_eq!(shared.length(), Millis::new(30_000));
    }

    #[test]
    fn the_same_pictures_encoded_a_little_differently_are_still_the_same() {
        let titles = MadeUpFilm::new(7).pictures(40);
        let mut noise = MadeUpFilm::new(9);
        // Every pixel moved by up to six shades, and the whole a little
        // brighter, as a second encoding and another master would.
        let blurred: Vec<Vec<u8>> = titles
            .iter()
            .map(|picture| {
                picture
                    .iter()
                    .map(|&value| {
                        (i32::from(value) + 10 + (noise.number() % 13) as i32 - 6).clamp(0, 255)
                            as u8
                    })
                    .collect()
            })
            .collect();
        let shared = what_they_have_in_common(
            &Seen::of(&joined(&[&titles])),
            &Seen::of(&joined(&[&blurred])),
        )
        .expect("the same pictures");
        assert_eq!(shared.length(), Millis::new(20_000));
    }

    #[test]
    fn a_black_screen_is_shared_by_everybody_and_is_never_a_likeness() {
        let first = joined(&[
            &MadeUpFilm::new(1).pictures(20),
            &black(30),
            &MadeUpFilm::new(2).pictures(20),
        ]);
        let second = joined(&[
            &MadeUpFilm::new(3).pictures(20),
            &black(30),
            &MadeUpFilm::new(4).pictures(20),
        ]);
        let shared = what_they_have_in_common(&Seen::of(&first), &Seen::of(&second));
        assert!(
            shared.is_none_or(|shared| shared.length() <= A_MOMENT),
            "two black screens share nothing: {shared:?}"
        );
    }

    #[test]
    fn titles_that_dip_to_black_for_a_moment_are_one_stretch() {
        let titles = MadeUpFilm::new(7).pictures(40);
        let with_a_dip = joined(&[&titles[..20], &black(4), &titles[20..]]);
        let shared = what_they_have_in_common(&Seen::of(&with_a_dip), &Seen::of(&with_a_dip))
            .expect("shared");
        assert_eq!(shared.length(), Millis::new(22_000));
    }

    #[test]
    fn a_moment_of_disagreement_is_carried_and_a_longer_one_ends_the_stretch() {
        let titles = MadeUpFilm::new(7).pictures(40);
        let mut other = titles.clone();
        // One second that differs: still one stretch.
        other[10] = MadeUpFilm::new(11).picture();
        other[11] = MadeUpFilm::new(12).picture();
        let shared = what_they_have_in_common(
            &Seen::of(&joined(&[&titles])),
            &Seen::of(&joined(&[&other])),
        )
        .expect("shared");
        assert_eq!(shared.length(), Millis::new(20_000));

        // Two seconds that differ: two stretches, the longer kept.
        for (at, picture) in other.iter_mut().enumerate().take(14).skip(10) {
            *picture = MadeUpFilm::new(20 + at as u64).picture();
        }
        let shared = what_they_have_in_common(
            &Seen::of(&joined(&[&titles])),
            &Seen::of(&joined(&[&other])),
        )
        .expect("shared");
        assert_eq!(shared.in_the_first().start, Millis::new(7_000));
        assert_eq!(shared.length(), Millis::new(13_000));
    }

    #[test]
    fn two_unrelated_stretches_share_next_to_nothing() {
        let first = joined(&[&MadeUpFilm::new(1).pictures(240)]);
        let second = joined(&[&MadeUpFilm::new(2).pictures(240)]);
        let shared = what_they_have_in_common(&Seen::of(&first), &Seen::of(&second));
        assert!(
            shared.is_none_or(|shared| shared.length() < Millis::new(2_000)),
            "a coincidence at most: {shared:?}"
        );
    }

    /// Words on black: a few lines of light on a black screen, each picture
    /// its own list of names.
    fn names_on_black(how_many: usize, seed: u64) -> Vec<Vec<u8>> {
        let mut film = MadeUpFilm::new(seed);
        (0..how_many)
            .map(|_| {
                let line = (film.number() % 20) as usize + 4;
                (0..A_PICTURE)
                    .map(|at| {
                        let (down, across) = (at / SIDE, at % SIDE);
                        let lit = (down == line || down == line + 3) && (8..24).contains(&across);
                        // Letters made tiny average into greys.
                        if lit { 110 } else { 2 }
                    })
                    .collect()
            })
            .collect()
    }

    /// The last shot closing in on a picture in the middle of a dark screen:
    /// dark all round, a bright patch at its heart, about four fifths black.
    fn closing_in(how_many: usize) -> Vec<Vec<u8>> {
        (0..how_many)
            .map(|_| {
                (0..A_PICTURE)
                    .map(|at| {
                        let (down, across) = (at / SIDE, at % SIDE);
                        if (10..22).contains(&down) && (10..22).contains(&across) { 170 } else { 12 }
                    })
                    .collect()
            })
            .collect()
    }

    #[test]
    fn closing_words_on_black_are_reached_back_over_from_the_cards_after_them() {
        // An episode, its closing names on black, a black pause among them,
        // then the cards every episode ends on.
        let film = joined(&[
            &MadeUpFilm::new(1).pictures(40),
            &names_on_black(20, 3),
            &black(3),
            &names_on_black(17, 4),
            &MadeUpFilm::new(9).pictures(20),
        ]);
        let seen = Seen::of(&film);
        let cards_begin = moment_of(80);
        assert_eq!(seen.words_on_black_before(cards_begin), moment_of(40));
    }

    #[test]
    fn words_on_black_stop_at_the_scene_before_them_and_a_dark_shot_is_no_words() {
        let film = joined(&[
            &MadeUpFilm::new(1).pictures(30),
            &closing_in(10),
            &black(2),
            &names_on_black(20, 3),
            &MadeUpFilm::new(9).pictures(10),
        ]);
        let seen = Seen::of(&film);
        assert_eq!(seen.words_on_black_before(moment_of(62)), moment_of(42));
        // Nothing of the kind just before: the start stays where it was.
        assert_eq!(seen.words_on_black_before(moment_of(20)), moment_of(20));
    }

    #[test]
    fn what_is_not_a_whole_picture_is_no_picture() {
        let mut grey = joined(&[&MadeUpFilm::new(1).pictures(3)]);
        grey.extend([0u8; 100]);
        assert_eq!(Seen::of(&grey).pictures(), 3);
        assert!(Seen::of(&[]).is_empty());
    }
}
