//! Heavy work standing aside for what cannot wait.
//!
//! Listening and translating take a processor or a graphics card for minutes
//! at a time. A film sent as it is needs neither, but one being converted needs
//! both, and somebody is in front of it: the work stops, gives back the memory
//! it holds, and goes on from where it was once the film is over. A pass over a
//! whole library stands aside the same way for a video somebody asked to have
//! subtitled at once.

use std::time::Duration;

use melyxar_core::job::JobStep;
use melyxar_jobs::JobHandle;

use crate::AppState;

/// How often it is asked whether the way is clear.
const EVERY: Duration = Duration::from_secs(5);

/// What the work stands aside for right now, as the step that says so on the
/// page, or nothing when it may go on.
pub(crate) async fn waited_for(state: &AppState, is_a_pass: bool) -> Option<JobStep> {
    let converting = match state.sessions() {
        Some(sessions) => sessions.live_count().await > 0,
        None => false,
    };
    if converting {
        return Some(JobStep::GivingWayToPlayback);
    }
    (is_a_pass && state.asked_videos().any()).then_some(JobStep::GivingWayToAnotherVideo)
}

/// Waits until the way is clear, the page saying what the job is waiting for,
/// then puts the job back at its own step. Answers at once when the job is
/// stopped.
pub(crate) async fn until_the_way_is_clear(state: &AppState, handle: &JobHandle, is_a_pass: bool, own: JobStep) {
    let mut shown = None;
    while !handle.is_cancelled()
        && let Some(step) = waited_for(state, is_a_pass).await
    {
        if shown != Some(step) {
            tracing::debug!(step = own.as_str(), waiting = step.as_str(), "heavy work stands aside");
            handle.shown_at(step).await;
            shown = Some(step);
        }
        tokio::time::sleep(EVERY).await;
    }
    handle.shown_at(own).await;
}
