//! A personal video with no subtitle, listened to.

use std::path::{Path, PathBuf};

use melyxar_app::AppState;
use melyxar_app::models::{Purpose, choose};
use melyxar_app::upkeep::UpkeepTask;
use melyxar_config::MediaToolsConfig;
use melyxar_core::job::JobState;
use melyxar_core::media::Generated;

use crate::setup::{a_model, a_program, a_server, files_kept, run, subtitles_of, waiting};

/// What the stand-in tool says it heard: a report of one block, as the real one writes it.
const REPORT: &str = r#"{"result":{"language":"en"},"transcription":[{"text":" Hello there.","offsets":{"from":0,"to":2000}}]}"#;

/// The subtitle file that block becomes.
const HEARD: &str = "1\n00:00:00,000 --> 00:00:02,000\nHello there.\n\n";

/// A stand-in for the speech tool: it finds where it is told to write, and
/// writes what the real one writes there.
fn a_tool_that_hears(folder: &Path) -> PathBuf {
    a_program(
        folder,
        "whisper-cli",
        &format!(
            "while [ $# -gt 0 ]; do\n\
               case \"$1\" in -of) out=\"$2\"; shift;; esac\n\
               shift\n\
             done\n\
             printf '%s' '{REPORT}' > \"$out.json\"\n"
        ),
    )
}

async fn a_model_chosen(state: &AppState) {
    a_model(&state.config().directories.speech_models(), "ggml-small.bin", 487_601_967);
    choose(state, Purpose::Listening, Some("small")).await.expect("chosen");
}

#[tokio::test]
async fn a_video_with_a_voice_and_no_subtitle_gets_one_marked_as_generated() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let tool = a_tool_that_hears(directory.path());
    let (state, library) =
        a_server(directory.path(), MediaToolsConfig { whisper_path: Some(tool), ..Default::default() }).await;

    // Nothing waits for a model that has not been chosen: nought, not a queue
    // that nothing will ever empty.
    assert_eq!(waiting(&state, UpkeepTask::Speech, &library).await, 0);
    a_model_chosen(&state).await;
    assert_eq!(
        waiting(&state, UpkeepTask::Speech, &library).await,
        1,
        "the video with a voice, and not the one with no sound at all"
    );

    assert_eq!(run(&state, UpkeepTask::Speech, &library).await, JobState::Succeeded);

    let holiday = subtitles_of(&state, &library, "Holiday.mkv").await;
    assert_eq!(holiday.len(), 1, "one subtitle was written: {holiday:?}");
    let (track, details, said) = &holiday[0];
    assert_eq!(details.generated, Some(Generated::Heard), "it says it was not written by a person");
    assert!(details.is_external && !details.is_hearing_impaired);
    assert_eq!(details.codec, "subrip");
    assert_eq!(track.language.as_deref(), Some("eng"), "the language the model heard");
    assert_eq!(said, HEARD);
    assert!(
        subtitles_of(&state, &library, "Silent.mkv").await.is_empty(),
        "a video with no sound has nothing to listen to"
    );

    // Done is done: a second pass finds nothing waiting and adds nothing.
    assert_eq!(waiting(&state, UpkeepTask::Speech, &library).await, 0);
    assert_eq!(run(&state, UpkeepTask::Speech, &library).await, JobState::Succeeded);
    assert_eq!(subtitles_of(&state, &library, "Holiday.mkv").await.len(), 1);

    // And the scratch folder that held the recording of its sound is gone.
    let left = std::fs::read_dir(state.config().directories.speech_scratch())
        .expect("the folder is there")
        .count();
    assert_eq!(left, 0, "nothing of the recording is left behind");
}

/// The way a tool that meets a file it cannot read does.
#[tokio::test]
async fn a_tool_that_cannot_listen_leaves_the_video_waiting_and_writes_nothing() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let tool = a_program(directory.path(), "whisper-cli", "echo 'cannot read this' >&2\nexit 1\n");
    let (state, library) =
        a_server(directory.path(), MediaToolsConfig { whisper_path: Some(tool), ..Default::default() }).await;
    a_model_chosen(&state).await;

    assert_eq!(run(&state, UpkeepTask::Speech, &library).await, JobState::Succeeded, "the pass ends, it does not hang");
    assert!(subtitles_of(&state, &library, "Holiday.mkv").await.is_empty());
    assert_eq!(
        waiting(&state, UpkeepTask::Speech, &library).await,
        1,
        "a reading that could not happen is not an answer about the file"
    );
    assert_eq!(files_kept(&state), 0, "no file is written for a track that was not");
}
