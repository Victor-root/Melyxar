//! What was heard in a video, translated.

use std::path::{Path, PathBuf};

use melyxar_app::AppState;
use melyxar_app::models::{Purpose, choose};
use melyxar_app::upkeep::UpkeepTask;
use melyxar_config::MediaToolsConfig;
use melyxar_core::id::{MediaSourceId, TrackId};
use melyxar_core::job::JobState;
use melyxar_core::library::Library;
use melyxar_core::media::{Generated, SubtitleDetails, SubtitleLayout, Track, TrackKind};

use crate::setup::{a_model, a_program, a_server, files_kept, run, subtitles_of, the_video, waiting};
use crate::stand_in::{A_CARD, a_llama};

const HEARD: &str = "1\n00:00:00,000 --> 00:00:02,000\nHello there.\n\n2\n00:00:02,500 --> 00:00:04,000\nHow are you?\n\n";
const TRANSLATED: &str = "1\n00:00:00,000 --> 00:00:02,000\nHELLO THERE.\n\n2\n00:00:02,500 --> 00:00:04,000\nHOW ARE YOU?\n\n";

/// A server that translates into German with the light model, and a video in
/// which these words were heard in English.
async fn a_server_that_translates(directory: &Path, program: PathBuf, heard: &str) -> (AppState, Library, MediaSourceId) {
    let (state, library) =
        a_server(directory, MediaToolsConfig { llama_path: Some(program) }).await;
    let database = state.database();
    let source = the_video(&state, &library, "Holiday.mkv").await;
    std::fs::write(state.config().directories.downloaded_subtitles().join("heard.srt"), heard).expect("written");
    let track = Track {
        id: TrackId::new(),
        source_id: source,
        stream_index: 0,
        language: Some("eng".into()),
        title: None,
        is_default: false,
        is_forced: false,
        kind: TrackKind::Subtitle(SubtitleDetails {
            codec: "subrip".into(),
            layout: SubtitleLayout::Text,
            is_hearing_impaired: false,
            generated: Some(Generated::Heard),
            is_external: true,
            external_relative_path: None,
            downloaded_file: Some("heard.srt".into()),
        }),
    };
    database.store_listening(source, "cohere_2", 2, Some(&track)).await.expect("kept");

    translate_into_german(&state).await;
    (state, library, source)
}

/// With the light model.
pub async fn translate_into_german(state: &AppState) {
    let models = state.config().directories.translation_models();
    a_model(&models, "Hy-MT3-1.8B-Q8_0.gguf", 1_908_528_448);
    choose(state, Purpose::Translating, Some("hy_mt3_1_8b")).await.expect("chosen");
    melyxar_app::translation::set_language(state, Some("de")).await.expect("chosen");
}

#[tokio::test]
async fn what_was_heard_gets_its_translation_beside_it_and_another_language_takes_its_place() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let program = a_llama(directory.path(), "", "");
    let (state, library, _) = a_server_that_translates(directory.path(), program, HEARD).await;

    assert_eq!(waiting(&state, UpkeepTask::Translation, &library).await, 1);
    assert_eq!(run(&state, UpkeepTask::Translation, &library).await, JobState::Succeeded);
    assert_eq!(waiting(&state, UpkeepTask::Translation, &library).await, 0);
    let written = subtitles_of(&state, &library, "Holiday.mkv").await;
    assert_eq!(written.len(), 2, "the one heard is still there: {written:?}");
    let translation = |written: &[(Track, SubtitleDetails, String)]| {
        let found: Vec<_> = written.iter().filter(|(_, details, _)| details.generated == Some(Generated::Translated)).cloned().collect();
        assert_eq!(found.len(), 1, "one translation at a time: {found:?}");
        found[0].clone()
    };
    let (track, _, said) = translation(&written);
    assert_eq!(track.language.as_deref(), Some("ger"));
    assert_eq!(said, TRANSLATED);

    melyxar_app::translation::set_language(&state, Some("fr")).await.expect("chosen");
    assert_eq!(waiting(&state, UpkeepTask::Translation, &library).await, 1, "another language, another translation");
    assert_eq!(run(&state, UpkeepTask::Translation, &library).await, JobState::Succeeded);
    let (track, _, said) = translation(&subtitles_of(&state, &library, "Holiday.mkv").await);
    assert_eq!(track.language.as_deref(), Some("fre"));
    assert!(said.contains("HOW ARE YOU\u{a0}?"), "set the French way: {said}");
    assert_eq!(files_kept(&state), 2, "the file of the one before went with it");

    melyxar_app::translation::set_language(&state, Some("en")).await.expect("chosen");
    assert_eq!(waiting(&state, UpkeepTask::Translation, &library).await, 0, "it was heard in that language");
}

#[tokio::test]
async fn a_card_that_fails_is_given_up_for_the_processor() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let program = a_llama(directory.path(), A_CARD, "");
    let (state, library, _) = a_server_that_translates(directory.path(), program, HEARD).await;
    assert_eq!(run(&state, UpkeepTask::Translation, &library).await, JobState::Succeeded);
    let written = subtitles_of(&state, &library, "Holiday.mkv").await;
    assert!(written.iter().any(|(_, _, said)| said == TRANSLATED), "nothing was lost with the card: {written:?}");
}

#[tokio::test]
async fn a_program_that_does_not_work_leaves_the_video_waiting_and_writes_nothing() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let program = a_program(directory.path(), "llama-server", "echo 'not enough memory' >&2\nexit 1\n");
    let (state, library, _) = a_server_that_translates(directory.path(), program, HEARD).await;
    assert_eq!(run(&state, UpkeepTask::Translation, &library).await, JobState::Succeeded, "the pass ends, it does not hang");
    assert_eq!(waiting(&state, UpkeepTask::Translation, &library).await, 1);
    assert_eq!(files_kept(&state), 1, "the one that was heard and nothing else");
}

#[tokio::test]
async fn a_translation_that_makes_nothing_of_most_of_it_is_not_kept_nor_asked_again() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let program = a_llama(directory.path(), "", "");
    let heard = "1\n00:00:00,000 --> 00:00:02,000\nGibberish one.\n\n2\n00:00:03,000 --> 00:00:04,000\nGibberish two.\n\n3\n00:00:05,000 --> 00:00:06,000\nHello.\n\n";
    let (state, library, _) = a_server_that_translates(directory.path(), program, heard).await;
    assert_eq!(run(&state, UpkeepTask::Translation, &library).await, JobState::Succeeded);
    assert_eq!(subtitles_of(&state, &library, "Holiday.mkv").await.len(), 1);
    assert_eq!(waiting(&state, UpkeepTask::Translation, &library).await, 0);
}

#[tokio::test]
async fn a_sentence_the_program_falls_over_does_not_stop_the_others() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let program = a_llama(directory.path(), "", "");
    let heard = "1\n00:00:00,000 --> 00:00:02,000\nHello.\n\n2\n00:00:03,000 --> 00:00:04,000\nFall over this.\n\n3\n00:00:05,000 --> 00:00:06,000\nGoodbye.\n\n";
    let (state, library, _) = a_server_that_translates(directory.path(), program, heard).await;
    assert_eq!(run(&state, UpkeepTask::Translation, &library).await, JobState::Succeeded);
    assert_eq!(waiting(&state, UpkeepTask::Translation, &library).await, 0);
    let written = subtitles_of(&state, &library, "Holiday.mkv").await;
    let (_, _, said) = written
        .iter()
        .find(|(_, details, _)| details.generated == Some(Generated::Translated))
        .expect("a translation all the same");
    assert!(said.contains("HELLO.") && said.contains("Fall over this.") && said.contains("GOODBYE."), "{said}");
}
