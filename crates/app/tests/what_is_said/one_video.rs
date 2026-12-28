//! One video asked for by itself, with or without a pass under way.

use std::path::Path;
use std::time::Duration;

use melyxar_app::AppState;
use melyxar_app::upkeep::{self, UpkeepTask};
use melyxar_app::video_listening::{self, Standing};
use melyxar_core::id::{JobId, MediaSourceId};
use melyxar_core::job::{JobKind, JobPriority, JobState, JobStep};
use melyxar_core::library::{Library, LibraryOptions};
use melyxar_core::media::Generated;
use melyxar_jobs::StartedJob;

use crate::listening::{SAID, a_server_that_listens};
use crate::setup::{files_kept, scan, subtitles_of, the_video};
use crate::stand_in::{a_llama, hold};
use crate::translating::translate_into_german;

async fn asked(state: &AppState, video: MediaSourceId) -> StartedJob {
    video_listening::start(state, video, JobPriority::REQUESTED).await.expect("it starts")
}

async fn standing(state: &AppState, video: MediaSourceId) -> Standing {
    video_listening::standing(state, video).await.expect("read")
}

/// Waits for a job to be at this step.
async fn until_at(state: &AppState, job: JobId, step: JobStep) {
    let reached = async {
        while state.database().job(job).await.expect("read").expect("there").step != Some(step) {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    };
    tokio::time::timeout(Duration::from_secs(30), reached).await.expect("it gets there");
}

/// A server that listens and two videos with a voice, the pass over them
/// under way and kept on the first one until `hold` is removed.
async fn a_pass_under_way(directory: &Path) -> (AppState, Library, StartedJob, std::path::PathBuf) {
    let (state, library) = a_server_that_listens(directory, a_llama(directory, "", SAID)).await;
    let media = directory.join("media");
    std::fs::copy(media.join("Holiday.mkv"), media.join("Outing.mkv")).expect("another video");
    scan(&state, &library).await;
    let held = hold(directory);
    let pass = upkeep::start(&state, UpkeepTask::Speech, library.clone(), JobPriority::BACKGROUND).await.expect("started");
    until_at(&state, pass.id, JobStep::ListeningToSpeech).await;
    // Long enough for its question to be with the model.
    tokio::time::sleep(Duration::from_secs(1)).await;
    (state, library, pass, held)
}

#[tokio::test]
async fn one_video_is_heard_and_translated_at_once_whatever_its_library_wants() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let (state, library) = a_server_that_listens(directory.path(), a_llama(directory.path(), "", SAID)).await;
    state.database().set_library_options(library.id, LibraryOptions::default()).await.expect("nothing asked for");
    translate_into_german(&state).await;
    let video = the_video(&state, &library, "Holiday.mkv").await;

    assert_eq!(standing(&state, video).await, Standing::ToListen);
    assert_eq!(asked(&state, video).await.completion.await.expect("ends"), JobState::Succeeded);
    assert_eq!(standing(&state, video).await, Standing::Done);
    let written: Vec<_> =
        subtitles_of(&state, &library, "Holiday.mkv").await.into_iter().map(|(_, details, _)| details.generated).collect();
    assert_eq!(written, [Some(Generated::Heard), Some(Generated::Translated)]);
    assert!(video_listening::start(&state, video, JobPriority::REQUESTED).await.is_err(), "there is nothing left to do");

    // Another language asked for, what was heard is translated and not heard
    // again.
    let heard = subtitles_of(&state, &library, "Holiday.mkv").await[0].0.id;
    melyxar_app::translation::set_language(&state, Some("es")).await.expect("chosen");
    assert_eq!(standing(&state, video).await, Standing::ToTranslate);
    assert_eq!(asked(&state, video).await.completion.await.expect("ends"), JobState::Succeeded);
    let after = subtitles_of(&state, &library, "Holiday.mkv").await;
    assert_eq!(after[0].0.id, heard);
    assert_eq!(after[1].0.language.as_deref(), Some("spa"));
    assert_eq!(files_kept(&state), 2);
}

#[tokio::test]
async fn a_video_with_nothing_to_hear_is_refused_or_said_so() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let (state, library) = a_server_that_listens(directory.path(), a_llama(directory.path(), "", "")).await;
    let silent = the_video(&state, &library, "Silent.mkv").await;
    assert_eq!(standing(&state, silent).await, Standing::NoSound);
    assert!(video_listening::start(&state, silent, JobPriority::REQUESTED).await.is_err());

    let video = the_video(&state, &library, "Holiday.mkv").await;
    assert_eq!(asked(&state, video).await.completion.await.expect("ends"), JobState::Succeeded);
    assert_eq!(standing(&state, video).await, Standing::NothingSaid);

    melyxar_app::models::choose(&state, melyxar_app::models::Purpose::Listening, None).await.expect("none");
    assert_eq!(standing(&state, video).await, Standing::NotSetUp);
}

#[tokio::test]
async fn a_video_asked_for_goes_before_the_pass_which_then_goes_on_from_where_it_was() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let (state, library, pass, held) = a_pass_under_way(directory.path()).await;
    let outing = the_video(&state, &library, "Outing.mkv").await;

    let job = asked(&state, outing).await;
    until_at(&state, job.id, JobStep::GivingWayToAnotherVideo).await;
    assert!(video_listening::start(&state, outing, JobPriority::REQUESTED).await.is_err(), "once is enough");
    std::fs::remove_file(held).expect("let go");

    assert_eq!(job.completion.await.expect("ends"), JobState::Succeeded);
    let first = subtitles_of(&state, &library, "Outing.mkv").await;
    assert_eq!(first.len(), 1);
    assert!(subtitles_of(&state, &library, "Holiday.mkv").await.is_empty(), "the pass waited");

    assert_eq!(pass.completion.await.expect("ends"), JobState::Succeeded);
    assert_eq!(subtitles_of(&state, &library, "Holiday.mkv").await.len(), 1);
    let after = subtitles_of(&state, &library, "Outing.mkv").await;
    assert_eq!(after[0].0.id, first[0].0.id, "and the pass did not do it again");
}

#[tokio::test]
async fn a_pass_leaves_the_video_it_is_on_to_whoever_asks_for_it() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let (state, library, pass, held) = a_pass_under_way(directory.path()).await;
    let holiday = the_video(&state, &library, "Holiday.mkv").await;

    let job = asked(&state, holiday).await;
    // The model is held still: only a pass that left the video lets it start.
    until_at(&state, pass.id, JobStep::GivingWayToAnotherVideo).await;
    until_at(&state, job.id, JobStep::ListeningToSpeech).await;
    std::fs::remove_file(held).expect("let go");
    assert_eq!(job.completion.await.expect("ends"), JobState::Succeeded);
    assert_eq!(pass.completion.await.expect("ends"), JobState::Succeeded);
    for video in ["Holiday.mkv", "Outing.mkv"] {
        assert_eq!(subtitles_of(&state, &library, video).await.len(), 1, "{video}");
    }
    assert_eq!(files_kept(&state), 2);
}

#[tokio::test]
async fn one_that_is_stopped_while_it_waits_lets_the_pass_go_on() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let (state, library, pass, held) = a_pass_under_way(directory.path()).await;
    let outing = the_video(&state, &library, "Outing.mkv").await;
    let job = asked(&state, outing).await;
    until_at(&state, job.id, JobStep::GivingWayToAnotherVideo).await;
    assert!(state.jobs().cancel(job.id));
    assert_eq!(job.completion.await.expect("ends"), JobState::Cancelled);
    std::fs::remove_file(held).expect("let go");
    assert_eq!(pass.completion.await.expect("ends"), JobState::Succeeded);
    assert_eq!(subtitles_of(&state, &library, "Outing.mkv").await.len(), 1, "by the pass");
}

#[tokio::test]
async fn one_a_restart_cut_short_is_taken_up_again() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let (state, library) = a_server_that_listens(directory.path(), a_llama(directory.path(), "", SAID)).await;
    let video = the_video(&state, &library, "Holiday.mkv").await;
    let kind = JobKind::SubtitleOneVideo;
    for target in [video, MediaSourceId::new()] {
        state.database().create_job(kind, JobPriority::REQUESTED, Some(&target.to_string())).await.expect("under way");
    }
    let cut_short = state.jobs().close_interrupted().await.expect("closed");
    let taken_up = melyxar_app::startup::take_up_again_what_a_restart_cut_short(&state, &cut_short).await;
    assert_eq!(taken_up, 1, "and not the one of a video that is gone");
    let done = async {
        while standing(&state, video).await != Standing::Done {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    };
    tokio::time::timeout(Duration::from_secs(30), done).await.expect("it is done");
}
