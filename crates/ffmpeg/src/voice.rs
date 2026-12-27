//! The sound of a video or of a song, set apart to be listened to.
//!
//! The models that listen take one channel of plain samples at a rate of their
//! own, whatever the file carries. That recording is written to the disk
//! before it is listened to: a long video makes a few hundred megabytes of it.

use std::ffi::OsString;
use std::path::Path;

use tokio::process::Command as TokioCommand;

use crate::process::{AskedToStop, output_of};
use crate::{FfmpegError, Result};

/// Writes one sound track of a file to `recording`, as samples of two bytes on
/// one channel and nothing else: the stream numbered so in the file, or its
/// first sound when none is said.
pub async fn set_apart(
    tools: &crate::ToolPaths,
    file: &Path,
    stream: Option<u32>,
    samples_a_second: u32,
    recording: &Path,
    asked_to_stop: AskedToStop,
) -> Result<()> {
    let mut arguments = arguments(file, stream, samples_a_second, recording);
    crate::formats::guard_the_one_input(&mut arguments, tools.allowed_formats());
    let mut command = TokioCommand::new(&tools.ffmpeg);
    command.args(arguments);
    let output = output_of(command, asked_to_stop).await?;
    match output.status.success() {
        true => Ok(()),
        false => Err(FfmpegError::from_output("ffmpeg", &output)),
    }
}

/// What the encoder is told.
fn arguments(file: &Path, stream: Option<u32>, samples_a_second: u32, recording: &Path) -> Vec<OsString> {
    let mut arguments: Vec<OsString> =
        ["-hide_banner", "-nostats", "-nostdin", "-loglevel", "error"].map(OsString::from).to_vec();
    // The whole sound is written to the disk before it is listened to.
    arguments.extend(crate::reading::no_further_than_believable());
    arguments.extend(["-i".into(), file.as_os_str().to_os_string()]);
    let which = stream.map_or_else(|| "0:a:0".to_string(), |stream| format!("0:{stream}"));
    let rate = samples_a_second.to_string();
    arguments.extend(
        ["-map", &which, "-vn", "-ac", "1", "-ar", &rate, "-c:a", "pcm_s16le", "-f", "s16le", "-y"].map(OsString::from),
    );
    arguments.push(recording.as_os_str().to_os_string());
    arguments
}

#[cfg(test)]
mod tests {
    use super::*;

    fn told(stream: Option<u32>) -> String {
        arguments(Path::new("/media/clip.mkv"), stream, 16_000, Path::new("/tmp/sound"))
            .iter()
            .map(|argument| argument.to_string_lossy())
            .collect::<Vec<_>>()
            .join(" ")
    }

    #[test]
    fn the_recording_is_plain_samples_on_one_channel_of_the_track_asked_for() {
        let first = told(None);
        assert!(first.contains("-i /media/clip.mkv -map 0:a:0 -vn -ac 1 -ar 16000"), "{first}");
        assert!(first.ends_with("-f s16le -y /tmp/sound"), "{first}");
        assert!(told(Some(3)).contains("-map 0:3 "));
    }

    #[tokio::test]
    async fn a_second_of_sound_is_a_second_of_samples_and_a_file_without_any_is_a_fault() {
        let folder = tempfile::tempdir().expect("folder");
        let tools = crate::testing::tools();
        let (sounding, silent) = (folder.path().join("sounding.wav"), folder.path().join("silent.mkv"));
        for (what, file) in [("sine=duration=1:sample_rate=44100", &sounding), ("color=size=32x32:duration=1", &silent)] {
            let made = TokioCommand::new(&tools.ffmpeg)
                .args(["-loglevel", "error", "-f", "lavfi", "-i", what])
                .arg(file)
                .status()
                .await
                .expect("the tool runs");
            assert!(made.success());
        }
        let recording = folder.path().join("sound");
        let set_apart = |file| super::set_apart(&tools, file, None, 16_000, &recording, AskedToStop::never());
        set_apart(&sounding).await.expect("written");
        assert_eq!(std::fs::metadata(&recording).expect("there").len(), 32_000);
        assert!(set_apart(&silent).await.is_err());
    }
}
