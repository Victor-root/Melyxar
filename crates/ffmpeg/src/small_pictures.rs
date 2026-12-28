//! Reading a stretch of a film's picture as tiny grey pictures, two a second.
//!
//! The pictures twin of `sound.rs`, for the same comparison of two episodes:
//! the closing titles of a series are often the same cards every week over
//! different music, which only the picture can tell. What comes back is what
//! `melyxar-sight` reads, thirty two pixels a side, one byte a pixel, picture
//! after picture.
//!
//! Decoding the picture is what the sound's reading was built to avoid, and it
//! is the whole cost of this. So the card decodes it when it can, and makes it
//! small there before it comes down: measured on four minutes of a Blu-ray
//! episode, six seconds on the card against eleven on the processor, the
//! reading of the disk itself taking three of them cold and nothing warm. The
//! sound of the same stretch is read just before, which is what leaves it warm.

use std::ffi::OsString;
use std::path::Path;

use melyxar_core::time::Millis;
use tokio::process::Command as TokioCommand;

use crate::hardware::{Card, Treatment};
use crate::process::AskedToStop;
use crate::{FfmpegError, Result};

/// How many pictures of one second come back, and how wide and tall each one
/// is. The same numbers `melyxar-sight` reads, held together by a test in the
/// crate that uses both, as the sound's are.
pub const PICTURES_A_SECOND: u32 = 2;
pub const SIDE: usize = 32;

/// How tall the card makes the picture before it comes down to the processor,
/// which makes it the last bit smaller: small enough that bringing it down
/// costs nothing, large enough that the processor's own reduction still
/// averages a few pixels into each.
const MADE_SMALL_ON_THE_CARD: i32 = 64;

/// Builds the reading of one stretch of the picture, on `card` when it is
/// given one that reads the film.
pub fn small_pictures_arguments(
    file: &Path,
    from: Millis,
    how_long: Millis,
    card: Option<&Card>,
) -> Vec<OsString> {
    let mut arguments: Vec<OsString> = ["-hide_banner", "-loglevel", "error", "-nostdin"]
        .into_iter()
        .map(OsString::from)
        .collect();
    if let Some(card) = card {
        arguments.extend(
            card.opening_arguments(true, &Treatment::default())
                .into_iter()
                .map(OsString::from),
        );
    }

    // Two a second first, so that nothing is made smaller or brought down
    // that is then thrown away.
    let mut filters = vec![format!("fps={PICTURES_A_SECOND}")];
    if let Some(card) = card {
        filters.extend(card.filters_until_it_comes_down(
            Some(MADE_SMALL_ON_THE_CARD),
            &Treatment::default(),
            true,
        ));
        filters.extend(["hwdownload".to_string(), "format=nv12".to_string()]);
    }
    filters.push(format!("scale={SIDE}:{SIDE}:flags=area"));
    filters.push("format=gray".to_string());

    arguments.extend(
        [
            // Before the file, so that the tool moves to the stretch rather
            // than decoding everything up to it.
            "-ss".to_string(),
            seconds(from),
            "-i".to_string(),
        ]
        .into_iter()
        .map(OsString::from),
    );
    arguments.push(file.as_os_str().to_os_string());
    arguments.extend(
        [
            "-t".to_string(),
            seconds(how_long),
            "-map".to_string(),
            "0:v:0".to_string(),
            // Nothing but the picture: neither sound nor words is decoded to
            // write down a few pictures.
            "-an".to_string(),
            "-sn".to_string(),
            "-dn".to_string(),
            "-vf".to_string(),
            filters.join(","),
            "-f".to_string(),
            "rawvideo".to_string(),
            "-pix_fmt".to_string(),
            "gray".to_string(),
            "-".to_string(),
        ]
        .into_iter()
        .map(OsString::from),
    );
    arguments
}

/// Reads one stretch of the picture as tiny grey pictures, [`SIDE`] pixels a
/// side, [`PICTURES_A_SECOND`] of them a second, one after the other.
///
/// Four minutes come back as under half a megabyte, answered whole for the
/// reason the sound is. A stretch the file does not reach comes back empty
/// rather than as a fault.
pub async fn small_pictures_of(
    tools: &crate::ToolPaths,
    file: &Path,
    from: Millis,
    how_long: Millis,
    card: Option<&Card>,
    asked_to_stop: AskedToStop,
) -> Result<Vec<u8>> {
    let mut builder = TokioCommand::new(&tools.ffmpeg);
    let mut args = small_pictures_arguments(file, from, how_long, card);
    crate::formats::guard_the_one_input(&mut args, tools.allowed_formats());
    builder.args(args);
    let output = crate::process::output_of(builder, asked_to_stop).await?;

    if !output.status.success() {
        return Err(FfmpegError::from_output("ffmpeg", &output));
    }
    Ok(output.stdout)
}

/// A moment written the way the tool reads one.
fn seconds(moment: Millis) -> String {
    format!("{}.{:03}", moment.get() / 1_000, moment.get().abs() % 1_000)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn written(arguments: &[OsString]) -> Vec<String> {
        arguments
            .iter()
            .map(|value| value.to_string_lossy().into_owned())
            .collect()
    }

    fn after<'a>(arguments: &'a [String], option: &str) -> &'a str {
        let at = arguments
            .iter()
            .position(|value| value == option)
            .unwrap_or_else(|| panic!("{option} is asked for: {arguments:?}"));
        &arguments[at + 1]
    }

    #[test]
    fn the_processor_is_sent_to_the_stretch_and_brings_back_tiny_grey_pictures() {
        let arguments = written(&small_pictures_arguments(
            &PathBuf::from("/series/Quiet.Harbour.S01E02.mkv"),
            Millis::new(2_400_000),
            Millis::new(240_000),
            None,
        ));
        let input = arguments
            .iter()
            .position(|value| value == "-i")
            .expect("an input");
        let moved = arguments
            .iter()
            .position(|value| value == "-ss")
            .expect("moved");
        assert!(
            moved < input,
            "the tool moves before it reads: {arguments:?}"
        );
        assert_eq!(after(&arguments, "-ss"), "2400.000");
        assert_eq!(after(&arguments, "-t"), "240.000");
        assert_eq!(after(&arguments, "-map"), "0:v:0");
        assert_eq!(
            after(&arguments, "-vf"),
            "fps=2,scale=32:32:flags=area,format=gray"
        );
        assert!(
            !arguments.iter().any(|value| value == "-hwaccel"),
            "{arguments:?}"
        );
    }

    #[test]
    fn a_card_reads_the_film_makes_it_small_and_brings_it_down() {
        let card = crate::hardware::test_cards::intel(true, false);
        let arguments = written(&small_pictures_arguments(
            &PathBuf::from("/series/Quiet.Harbour.S01E02.mkv"),
            Millis::ZERO,
            Millis::new(240_000),
            Some(&card),
        ));
        let input = arguments
            .iter()
            .position(|value| value == "-i")
            .expect("an input");
        let read_on_the_card = arguments
            .iter()
            .position(|value| value == "-hwaccel")
            .expect("the card reads the film");
        assert!(read_on_the_card < input, "{arguments:?}");
        let filters = after(&arguments, "-vf");
        assert!(filters.starts_with("fps=2,scale_vaapi="), "{filters}");
        assert!(
            filters.ends_with("hwdownload,format=nv12,scale=32:32:flags=area,format=gray"),
            "{filters}"
        );
    }

    #[tokio::test]
    async fn a_real_film_comes_back_as_two_tiny_pictures_a_second() {
        let directory = tempfile::tempdir().expect("temporary directory");
        let source = directory.path().join("film.mkv");
        let made = tokio::process::Command::new("ffmpeg")
            .args([
                "-hide_banner",
                "-loglevel",
                "error",
                "-y",
                "-f",
                "lavfi",
                "-i",
            ])
            .arg("testsrc2=size=320x180:rate=24:duration=8")
            .args(["-c:v", "libx264", "-preset", "ultrafast"])
            .arg(&source)
            .output()
            .await
            .expect("the tool runs");
        assert!(made.status.success());

        let tools = crate::testing::tools();
        let pictures = small_pictures_of(
            &tools,
            &source,
            Millis::new(2_000),
            Millis::new(4_000),
            None,
            AskedToStop::never(),
        )
        .await
        .expect("the pictures are read");
        assert_eq!(
            pictures.len(),
            8 * SIDE * SIDE,
            "four seconds, two a second"
        );

        let past_the_end = small_pictures_of(
            &tools,
            &source,
            Millis::new(60_000),
            Millis::new(4_000),
            None,
            AskedToStop::never(),
        )
        .await
        .expect("nothing there is no fault");
        assert!(past_the_end.is_empty());
    }
}
