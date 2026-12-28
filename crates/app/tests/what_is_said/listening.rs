//! A personal video with no subtitle, listened to.

use std::path::{Path, PathBuf};

use melyxar_app::AppState;
use melyxar_app::models::{Purpose, choose};
use melyxar_app::upkeep::UpkeepTask;
use melyxar_config::MediaToolsConfig;
use melyxar_core::id::TrackId;
use melyxar_core::job::JobState;
use melyxar_core::library::Library;
use melyxar_core::media::Generated;
use melyxar_metadata::speech_models;

use crate::setup::{a_model, a_program, a_server, files_kept, run, subtitles_of, the_video, waiting};
use crate::stand_in::{A_CARD, FALLS_OVER, a_llama, a_model_that_places};

/// What is said in every video, and the subtitle it makes: a quarter of a
/// second to each word, and what it takes to read them.
pub const SAID: &str = "Bonjour tout le monde. Il fait vraiment beau !";
const HEARD: &str = "1\n00:00:00,000 --> 00:00:02,705\nBonjour tout le monde.\nIl fait vraiment beau\u{a0}!\n\n";

/// A server whose library is listened to by this program, with the light model.
pub async fn a_server_that_listens(directory: &Path, program: PathBuf) -> (AppState, Library) {
    let media_tools = MediaToolsConfig { llama_path: Some(program) };
    let (state, library) = a_server(directory, media_tools).await;
    // Nothing waits for a model that has not been chosen: nought, not a queue
    // that nothing will ever empty.
    assert_eq!(waiting(&state, UpkeepTask::Speech, &library).await, 0);
    use_the_model(&state, "cohere_2_nano").await;
    (state, library)
}

async fn use_the_model(state: &AppState, id: &str) {
    let folder = state.config().directories.speech_models();
    let model = speech_models::MODELS.iter().find(|model| model.id == id).expect("offered");
    for file in model.files {
        match *file == speech_models::PLACER {
            true => a_model_that_places(&folder.join(file.name), file.bytes),
            false => a_model(&folder, file.name, file.bytes),
        }
    }
    choose(state, Purpose::Listening, Some(id)).await.expect("chosen");
}

#[tokio::test]
async fn a_video_with_a_voice_and_no_subtitle_gets_one_marked_as_generated() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let (state, library) = a_server_that_listens(directory.path(), a_llama(directory.path(), "", SAID)).await;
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
    assert_eq!(track.language.as_deref(), Some("fre"), "the language it was said in");
    assert_eq!(said, HEARD);
    assert!(
        subtitles_of(&state, &library, "Silent.mkv").await.is_empty(),
        "a video with no sound has nothing to listen to"
    );

    // Done is done: a second pass finds nothing waiting and adds nothing.
    assert_eq!(waiting(&state, UpkeepTask::Speech, &library).await, 0);
    assert_eq!(run(&state, UpkeepTask::Speech, &library).await, JobState::Succeeded);
    assert_eq!(subtitles_of(&state, &library, "Holiday.mkv").await.len(), 1);

    // And the recording of its sound is gone.
    let left = std::fs::read_dir(state.config().directories.speech_scratch()).expect("the folder is there").count();
    assert_eq!(left, 0, "nothing of the recording is left behind");
}

#[tokio::test]
async fn a_video_where_nobody_speaks_is_listened_to_once() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let (state, library) = a_server_that_listens(directory.path(), a_llama(directory.path(), "", "")).await;
    assert_eq!(run(&state, UpkeepTask::Speech, &library).await, JobState::Succeeded);
    assert!(subtitles_of(&state, &library, "Holiday.mkv").await.is_empty());
    assert_eq!(waiting(&state, UpkeepTask::Speech, &library).await, 0);
}

#[tokio::test]
async fn a_better_model_listens_again_and_what_it_hears_takes_the_place_of_the_rest() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let (state, library) = a_server_that_listens(directory.path(), a_llama(directory.path(), "", SAID)).await;
    let video = the_video(&state, &library, "Holiday.mkv").await;
    assert_eq!(run(&state, UpkeepTask::Speech, &library).await, JobState::Succeeded);
    let before: Vec<TrackId> = subtitles_of(&state, &library, "Holiday.mkv").await.iter().map(|(track, _, _)| track.id).collect();
    state.database().store_translation(video, "ger", "hy_mt3_7b", None).await.expect("nothing to translate");

    use_the_model(&state, "cohere_2").await;
    assert_eq!(waiting(&state, UpkeepTask::Speech, &library).await, 1);
    assert_eq!(run(&state, UpkeepTask::Speech, &library).await, JobState::Succeeded);
    let after = subtitles_of(&state, &library, "Holiday.mkv").await;
    assert_eq!(after.len(), 1, "{after:?}");
    assert!(!before.contains(&after[0].0.id));
    assert_eq!(files_kept(&state), 1, "the file of the one before went with it");

    // The light one chosen again has nothing to add.
    choose(&state, Purpose::Listening, Some("cohere_2_nano")).await.expect("chosen");
    assert_eq!(waiting(&state, UpkeepTask::Speech, &library).await, 0);
}

#[tokio::test]
async fn a_card_that_fails_is_given_up_for_the_processor() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let (state, library) = a_server_that_listens(directory.path(), a_llama(directory.path(), A_CARD, SAID)).await;
    assert_eq!(run(&state, UpkeepTask::Speech, &library).await, JobState::Succeeded);
    let holiday = subtitles_of(&state, &library, "Holiday.mkv").await;
    assert_eq!(holiday.first().map(|(_, _, said)| said.as_str()), Some(HEARD), "nothing was lost with the card");
}

/// The way one does on a machine it was not built for: it will not start, or
/// starts and stops at the first thing it has to work out.
#[tokio::test]
async fn a_program_that_does_not_work_says_nothing_of_the_video() {
    for starts in [false, true] {
        let directory = tempfile::tempdir().expect("temporary directory");
        let program = match starts {
            true => a_llama(directory.path(), "", FALLS_OVER),
            false => a_program(directory.path(), "llama-server", "echo 'not enough memory' >&2\nexit 1\n"),
        };
        let (state, library) = a_server_that_listens(directory.path(), program).await;
        for _ in 0..4 {
            assert_eq!(run(&state, UpkeepTask::Speech, &library).await, JobState::Succeeded, "the pass ends, it does not hang");
        }
        assert!(subtitles_of(&state, &library, "Holiday.mkv").await.is_empty());
        assert_eq!(waiting(&state, UpkeepTask::Speech, &library).await, 1, "it is not the video that is at fault");
        assert_eq!(files_kept(&state), 0, "no file is written for a track that was not");
    }
}

#[tokio::test]
async fn a_video_nothing_can_be_made_of_is_given_up_on_after_three_nights() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let (state, library) = a_server_that_listens(directory.path(), a_llama(directory.path(), "", SAID)).await;
    // Its disk away for as many nights says nothing of the video.
    let media = directory.path().join("media");
    std::fs::rename(&media, directory.path().join("away")).expect("away");
    for _ in 0..3 {
        assert_eq!(run(&state, UpkeepTask::Speech, &library).await, JobState::Succeeded);
    }
    std::fs::rename(directory.path().join("away"), &media).expect("back");

    std::fs::write(media.join("Holiday.mkv"), "not a video any more").expect("written");
    for night in 0..3 {
        assert_eq!(waiting(&state, UpkeepTask::Speech, &library).await, 1, "night {night}");
        assert_eq!(run(&state, UpkeepTask::Speech, &library).await, JobState::Succeeded);
    }
    assert_eq!(waiting(&state, UpkeepTask::Speech, &library).await, 0);
    use_the_model(&state, "cohere_2").await;
    assert_eq!(waiting(&state, UpkeepTask::Speech, &library).await, 1, "another model may do better");
}
