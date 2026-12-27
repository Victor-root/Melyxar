//! The recording that is listened to, a piece at a time.

use std::path::Path;

use tokio::fs::File;
use tokio::io::{AsyncReadExt, BufReader};

/// How many samples a second the models are made for, and a recording holds.
pub const RATE: u32 = 16_000;
/// The samples of a millisecond.
const A_MILLISECOND: usize = RATE as usize / 1_000;

/// The longest piece, in samples: what the models take at once. They hear a
/// long piece better than a short one, for having more of what is being said.
const LONGEST: usize = 30_000 * A_MILLISECOND;
/// How long the calm looked for between two pieces is: half a second, which
/// falls between two sentences rather than between two syllables.
const A_CALM: usize = 500 * A_MILLISECOND;
/// How finely it is looked for.
const A_MOMENT: usize = 50 * A_MILLISECOND;

/// What a stretch is measured in to say how loud it is.
const LOUDNESS_OVER: usize = 100 * A_MILLISECOND;
/// Nothing in a piece louder than this, and there is nothing in it: the noise
/// of a microphone nobody speaks to is well above.
const SILENCE: f64 = 18.0;

/// One stretch of the recording, listened to on its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Piece {
    /// Where it starts in the recording.
    pub from_ms: u64,
    pub samples: Vec<i16>,
}

impl Piece {
    pub fn lasts_ms(&self) -> u64 {
        (self.samples.len() / A_MILLISECOND) as u64
    }

    /// Whether there is nothing at all to be heard in it.
    pub(crate) fn is_silent(&self) -> bool {
        self.samples.chunks(LOUDNESS_OVER).all(|samples| loudness(samples) < SILENCE)
    }

    /// The same in two, cut where it is calmest around the middle.
    pub(crate) fn halves(mut self) -> (Self, Self) {
        let quarter = self.samples.len() / 4;
        let at = quarter + calmest(&self.samples[quarter..3 * quarter]);
        let second = Self {
            from_ms: self.from_ms + (at / A_MILLISECOND) as u64,
            samples: self.samples.split_off(at),
        };
        (self, second)
    }
}

/// How loud a stretch is, whatever its length.
pub(crate) fn loudness(samples: &[i16]) -> f64 {
    let whole: f64 = samples.iter().map(|sample| f64::from(*sample).powi(2)).sum();
    (whole / samples.len().max(1) as f64).sqrt()
}

/// The middle of the calmest half second of a stretch.
fn calmest(samples: &[i16]) -> usize {
    let moments: Vec<f64> = samples.chunks(A_MOMENT).map(|moment| loudness(moment).powi(2)).collect();
    let over = A_CALM / A_MOMENT;
    let calm = moments
        .windows(over)
        .map(|window| window.iter().sum::<f64>())
        .enumerate()
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map_or(moments.len() / 2, |(at, _)| at + over / 2);
    (calm * A_MOMENT).min(samples.len())
}

/// A recording on the disk: plain samples of two bytes, on one channel, at
/// `RATE`, and nothing else. A long one is hundreds of megabytes, so no more
/// of it is held than the piece being listened to.
pub struct Recording {
    file: BufReader<File>,
    /// What was read and is not in a piece yet.
    ahead: Vec<i16>,
    from_ms: u64,
    lasts_ms: u64,
    ended: bool,
}

impl Recording {
    pub async fn open(path: &Path) -> std::io::Result<Self> {
        let file = File::open(path).await?;
        let samples = file.metadata().await?.len() / 2;
        Ok(Self {
            file: BufReader::with_capacity(1 << 20, file),
            ahead: Vec::with_capacity(LONGEST),
            from_ms: 0,
            lasts_ms: samples / A_MILLISECOND as u64,
            ended: false,
        })
    }

    pub fn lasts_ms(&self) -> u64 {
        self.lasts_ms
    }

    /// The next piece: all that is left when that is short enough, else what
    /// comes before the calmest moment of the second half of what may be.
    pub(crate) async fn next(&mut self) -> std::io::Result<Option<Piece>> {
        while !self.ended && self.ahead.len() < LONGEST {
            let mut bytes = vec![0; (LONGEST - self.ahead.len()) * 2];
            let mut read = 0;
            while read < bytes.len() {
                match self.file.read(&mut bytes[read..]).await? {
                    0 => {
                        self.ended = true;
                        break;
                    }
                    more => read += more,
                }
            }
            self.ahead.extend(bytes[..read].as_chunks().0.iter().map(|sample| i16::from_le_bytes(*sample)));
        }
        if self.ahead.is_empty() {
            return Ok(None);
        }
        let at = match self.ended && self.ahead.len() < LONGEST {
            true => self.ahead.len(),
            false => LONGEST / 2 + calmest(&self.ahead[LONGEST / 2..]),
        };
        let left = self.ahead.split_off(at);
        let piece = Piece { from_ms: self.from_ms, samples: std::mem::replace(&mut self.ahead, left) };
        self.from_ms += piece.lasts_ms();
        Ok(Some(piece))
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// So many milliseconds of a sound this loud, near enough.
    pub(crate) fn sounding(ms: usize, loud: i16) -> Vec<i16> {
        (0..ms * A_MILLISECOND).map(|at| if at % 20 < 10 { loud } else { -loud }).collect()
    }

    pub(crate) async fn recorded(samples: &[i16]) -> (tempfile::TempDir, Recording) {
        let folder = tempfile::tempdir().expect("folder");
        let path = folder.path().join("sound.raw");
        std::fs::write(&path, samples.iter().flat_map(|sample| sample.to_le_bytes()).collect::<Vec<u8>>()).expect("written");
        let recording = Recording::open(&path).await.expect("opened");
        (folder, recording)
    }

    async fn pieces_of(samples: &[i16]) -> Vec<(u64, u64)> {
        let (_folder, mut recording) = recorded(samples).await;
        let mut found = Vec::new();
        let mut again = Vec::new();
        while let Some(piece) = recording.next().await.expect("read") {
            found.push((piece.from_ms, piece.lasts_ms()));
            again.extend(piece.samples);
        }
        assert_eq!(again, samples, "nothing is lost between two pieces");
        found
    }

    #[tokio::test]
    async fn a_short_recording_is_one_piece_and_an_empty_one_none() {
        assert_eq!(pieces_of(&sounding(12_000, 4_000)).await, [(0, 12_000)]);
        assert!(pieces_of(&[]).await.is_empty());
    }

    #[tokio::test]
    async fn a_long_one_is_cut_where_it_is_calmest_in_the_second_half() {
        let mut samples = sounding(8_000, 4_000);
        // Calm too early to be cut at, then a short breath, then a real pause.
        samples.extend(sounding(1_000, 10));
        samples.extend(sounding(9_000, 4_000));
        samples.extend(sounding(200, 100));
        samples.extend(sounding(3_800, 4_000));
        samples.extend(sounding(800, 100));
        samples.extend(sounding(20_000, 4_000));
        let pieces = pieces_of(&samples).await;
        assert_eq!(pieces.len(), 2);
        let cut = pieces[1].0;
        assert!((22_000..22_800).contains(&cut), "in the pause and not in the breath: {cut}");
        assert_eq!(pieces[0].1 + pieces[1].1, 42_800);
    }

    #[test]
    fn halves_are_cut_in_the_calm_nearest_the_middle_and_know_where_they_start() {
        let mut samples = sounding(9_000, 4_000);
        samples.extend(sounding(600, 0));
        samples.extend(sounding(10_400, 4_000));
        let (first, second) = Piece { from_ms: 60_000, samples }.halves();
        assert_eq!(first.from_ms, 60_000);
        assert!((69_000..69_600).contains(&second.from_ms), "{}", second.from_ms);
        assert_eq!(first.lasts_ms() + second.lasts_ms(), 20_000);
    }

    #[test]
    fn a_piece_is_silent_when_nothing_in_it_rises_above_nothing() {
        let quiet = Piece { from_ms: 0, samples: sounding(20_000, 6) };
        assert!(quiet.is_silent());
        let mut samples = sounding(20_000, 6);
        samples.extend(sounding(300, 400));
        assert!(!Piece { from_ms: 0, samples }.is_silent(), "a word said once is not silence");
    }
}
