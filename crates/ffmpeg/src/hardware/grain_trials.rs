//! The trials of a card that takes the grain off a film: whether the grain is
//! really gone, and how fast it goes.
//!
//! Both need more than the others. Whether grain is gone cannot be seen on a
//! picture made small, where there is none left whoever made it so: what the
//! card wrote is compared whole with the picture as it was before the grain.
//! And a card can take it off perfectly and be too slow to do it while
//! somebody watches, which a trial of ten pictures says nothing about.

use std::path::Path;
use std::process::Stdio;
use std::time::{Duration, Instant};

use tokio::io::{AsyncBufReadExt, AsyncReadExt, BufReader};
use tokio::process::Command as TokioCommand;

use super::trials::{
    reading, rebuilt_into, run_briefly, run_keeping, shortened, told, Sample, TrialInput,
    A_GENERATED_PICTURE, QUIET, TRIAL_PATIENCE,
};

/// How strong the grain laid on the generated picture is, on the tool's own
/// scale: that of a very grainy film, so that it is there to be taken off.
const GRAIN: &str = "noise=alls=10:allf=t";

/// Writes the generated picture with grain on it, in the codec every card
/// reads.
pub(super) async fn grainy_sample(ffmpeg: &Path) -> std::result::Result<Sample, String> {
    let sample = Sample::named("melyxar-card-grain");
    let arguments = QUIET
        .into_iter()
        .chain(["-y", "-f", "lavfi", "-i", A_GENERATED_PICTURE, "-an", "-vf", GRAIN])
        .chain(["-pix_fmt", "yuv420p", "-c:v", "libx264", "-preset", "ultrafast", "-crf", "8"])
        .map(str::to_string)
        .chain([sample.path().display().to_string()]);
    match run_briefly(ffmpeg, arguments).await {
        Ok((true, _)) => Ok(sample),
        Ok((false, said)) | Err(said) => Err(said),
    }
}

/// The most of the grain that may be left, in power, for it to have been taken
/// off.
const GRAIN_LEFT: f64 = 0.5;

/// A rate far above what a picture that size needs. Left to itself, an encoder
/// drops half of the grain to save room, and a filter that did nothing would
/// be taken for one that works.
const WRITTEN_AS_IT_IS: [&str; 2] = ["-b:v", "20M"];

/// Has the card take the grain off the grainy sample and sets what it wrote,
/// point by point, beside the picture as it was before the grain.
///
/// Looked at whole rather than made small as elsewhere: made small, a picture
/// has no grain left whoever made it so.
pub(super) async fn takes_grain_off(
    ffmpeg: &Path,
    opening: Vec<String>,
    encoder: &str,
    sample: &Path,
    filters: &str,
) -> (bool, String) {
    let made = Sample::named("melyxar-card-cleaned");
    let sample = TrialInput::File(sample);
    let written = rebuilt_into(
        ffmpeg,
        opening,
        &sample,
        filters,
        encoder,
        &WRITTEN_AS_IT_IS,
        made.path(),
    );
    if let Err(said) = written.await {
        return (false, said);
    }
    let clean = brightness_of(ffmpeg, &TrialInput::Generated).await;
    let grainy = brightness_of(ffmpeg, &sample).await;
    let cleaned = brightness_of(ffmpeg, &TrialInput::File(made.path())).await;
    told(match (clean, grainy, cleaned) {
        (Ok(clean), Ok(grainy), Ok(cleaned)) => {
            match (apart(&grainy, &clean), apart(&cleaned, &clean)) {
                (Some(before), Some(after)) => {
                    let said = format!("grain of power {before:.1}, {after:.1} left");
                    match after <= before * GRAIN_LEFT {
                        true => Ok(said),
                        false => Err(said),
                    }
                }
                _ => Err(format!(
                    "pictures of {} bytes were expected and {} came",
                    clean.len(),
                    cleaned.len()
                )),
            }
        }
        (Err(said), _, _) | (_, Err(said), _) | (_, _, Err(said)) => Err(said),
    })
}

/// The brightness of every picture of `input`, point by point.
async fn brightness_of(
    ffmpeg: &Path,
    input: &TrialInput<'_>,
) -> std::result::Result<Vec<u8>, String> {
    let arguments = QUIET.map(str::to_string).into_iter().chain(reading(input)).chain(
        ["-vf", "format=yuv420p,extractplanes=y", "-f", "rawvideo", "-"].map(str::to_string),
    );
    match run_keeping(ffmpeg, arguments, true).await {
        Ok((true, _, pictures)) => Ok(pictures),
        Ok((false, said, _)) | Err(said) => Err(said),
    }
}

/// How far two runs of pictures stand apart: the mean of the squares of what
/// separates them, point by point. Nothing when they are not of one length.
fn apart(one: &[u8], other: &[u8]) -> Option<f64> {
    (!one.is_empty() && one.len() == other.len()).then(|| {
        let sum: f64 = one
            .iter()
            .zip(other)
            .map(|(&a, &b)| (f64::from(a) - f64::from(b)).powi(2))
            .sum();
        sum / one.len() as f64
    })
}

/// How long a card is watched at work to tell its pace, and what it has to
/// have written by then for the pace to mean something. A slow one is given
/// longer, up to a point: too slow to count is an answer too.
const WATCHED_FOR: Duration = Duration::from_millis(600);
const AT_LEAST_WRITTEN: u64 = 16;
const WATCHED_AT_MOST: Duration = Duration::from_secs(3);

/// How many pictures a second a card gets through one chain, timed between
/// the first it writes and the last, so that what opening it takes is not
/// counted.
pub(super) async fn pace_through(
    ffmpeg: &Path,
    opening: Vec<String>,
    encoder: &str,
    sample: &Path,
    filters: &str,
) -> std::result::Result<f64, String> {
    let arguments = QUIET
        .map(str::to_string)
        .into_iter()
        .chain(["-progress", "pipe:1", "-stats_period", "0.05"].map(str::to_string))
        .chain(opening)
        .chain(["-stream_loop", "-1", "-i", &sample.display().to_string()].map(str::to_string))
        .chain(["-vf", filters, "-c:v", encoder, "-f", "null", "-"].map(str::to_string));
    let mut child = TokioCommand::new(ffmpeg)
        .args(arguments)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|error| error.to_string())?;
    let mut lines = BufReader::new(child.stdout.take().ok_or("the media tool says nothing")?).lines();

    let mut first: Option<(Instant, u64)> = None;
    let watching = async {
        while let Ok(Some(line)) = lines.next_line().await {
            let Some(written) = line
                .strip_prefix("frame=")
                .and_then(|count| count.trim().parse::<u64>().ok())
                .filter(|&count| count > 0)
            else {
                continue;
            };
            let (began, already) = *first.get_or_insert((Instant::now(), written));
            let (watched, since) = (began.elapsed(), written - already);
            if (watched >= WATCHED_FOR && since >= AT_LEAST_WRITTEN) || watched >= WATCHED_AT_MOST {
                return Some(since as f64 / watched.as_secs_f64());
            }
        }
        None
    };
    match tokio::time::timeout(TRIAL_PATIENCE, watching).await {
        Ok(Some(pace)) => Ok(pace),
        // It stopped on its own, which it never does without a word.
        Ok(None) => {
            let mut said = String::new();
            if let Some(mut stderr) = child.stderr.take() {
                let _ = stderr.read_to_string(&mut said).await;
            }
            Err(shortened(&said))
        }
        Err(_) => Err(format!(
            "the card wrote nothing within {} seconds",
            TRIAL_PATIENCE.as_secs()
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn grain_that_is_left_is_told_from_grain_that_is_gone() {
        // Run with what every machine has: handed on untouched, the grain is
        // all there, and the picture itself in its place has none.
        let tools = crate::testing::tools();
        let sample = grainy_sample(&tools.ffmpeg).await.expect("a sample is written");
        let (gone, said) =
            takes_grain_off(&tools.ffmpeg, Vec::new(), "libx264", sample.path(), "null").await;
        assert!(!gone, "{said}");
        assert!(said.contains("left"), "{said}");

        // Made blurry, a picture loses its grain and more: what is compared is
        // the picture, not how quiet it is.
        let (gone, said) =
            takes_grain_off(&tools.ffmpeg, Vec::new(), "libx264", sample.path(), "gblur=sigma=4").await;
        assert!(!gone, "{said}");
    }

    #[tokio::test]
    async fn a_pace_is_counted_in_the_pictures_written_while_watched() {
        let tools = crate::testing::tools();
        let sample = grainy_sample(&tools.ffmpeg).await.expect("a sample is written");
        let pace = pace_through(
            &tools.ffmpeg,
            Vec::new(),
            "libx264",
            sample.path(),
            // Held to a rate of its own, which is then the pace to find.
            "setpts=N/40/TB,realtime",
        )
        .await
        .expect("a pace is found");
        assert!((30.0..50.0).contains(&pace), "{pace}");
    }

    #[tokio::test]
    async fn a_chain_that_does_not_run_has_no_pace_and_says_why() {
        let tools = crate::testing::tools();
        let sample = grainy_sample(&tools.ffmpeg).await.expect("a sample is written");
        let refused =
            pace_through(&tools.ffmpeg, Vec::new(), "libx264", sample.path(), "no_such_filter").await;
        assert!(refused.expect_err("nothing ran").contains("no_such_filter"));
    }

    #[test]
    fn two_runs_of_pictures_of_different_lengths_are_not_compared() {
        assert_eq!(apart(&[1, 2, 3], &[1, 2, 5]), Some(4.0 / 3.0));
        assert_eq!(apart(&[1, 2], &[1]), None);
        assert_eq!(apart(&[], &[]), None);
    }
}
