//! One video subtitled by listening to it, for an administrator who will not
//! wait for the pass over its whole library.
//!
//! It is listened to and then translated, when a language to translate into
//! was chosen, as one job. What is asked for by hand is done whatever the
//! library wants and whatever subtitles the video has: only what a model good
//! enough already did is not done again. It goes before the passes, which
//! stand aside for it (see `asked_videos`).

use melyxar_core::id::MediaSourceId;
use melyxar_core::job::{JobKind, JobPriority, JobStep};
use melyxar_core::media::usual_sound;
use melyxar_jobs::{JobError, JobHandle, StartedJob};

use crate::attendant::unless_stopped;
use crate::speech::{Listener, listen_to_one};
use crate::translation::{Translator, translate_one};
use crate::{AppError, AppState, Result, speech, translation};

/// Where one video stands with the subtitles written by listening.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standing {
    /// No program that listens, or no model chosen.
    NotSetUp,
    /// It has no sound to listen to.
    NoSound,
    /// No model good enough has listened to it.
    ToListen,
    /// It was listened to, and what was heard waits to be translated.
    ToTranslate,
    /// It was listened to and nothing is said in it.
    NothingSaid,
    Done,
}

impl Standing {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NotSetUp => "not_set_up",
            Self::NoSound => "no_sound",
            Self::ToListen => "to_listen",
            Self::ToTranslate => "to_translate",
            Self::NothingSaid => "nothing_said",
            Self::Done => "done",
        }
    }
}

pub async fn standing(state: &AppState, source_id: MediaSourceId) -> Result<Standing> {
    let database = state.database();
    let Some(ready) = speech::ready(state).await? else {
        return Ok(Standing::NotSetUp);
    };
    if usual_sound(&database.tracks_of_source(source_id).await?).is_none() {
        return Ok(Standing::NoSound);
    }
    Ok(match database.lines_heard_in(source_id, &ready.wanted()).await? {
        None => Standing::ToListen,
        Some(0) => Standing::NothingSaid,
        Some(_) => match translation::ready(state).await? {
            Some(ready) if database.subtitle_awaiting_translation(source_id, &ready.wanted()).await?.is_some() => {
                Standing::ToTranslate
            }
            _ => Standing::Done,
        },
    })
}

/// Whether this video is being subtitled right now, or waits its turn to be.
pub async fn is_under_way(state: &AppState, source_id: MediaSourceId) -> Result<bool> {
    Ok(state.database().has_unfinished_job(JobKind::SubtitleOneVideo, Some(&source_id.to_string())).await?)
}

/// Starts it, as a job the page can follow and stop. Refused when there is
/// nothing to listen with, to, or for.
pub async fn start(state: &AppState, source_id: MediaSourceId, priority: JobPriority) -> Result<StartedJob> {
    crate::playable_file(state.database(), source_id).await?;
    let refused = match standing(state, source_id).await? {
        Standing::ToListen | Standing::ToTranslate => None,
        Standing::NotSetUp => Some(melyxar_core::Error::dependency_missing(
            "no program that listens or no listening model is set up",
        )),
        Standing::NoSound => Some(melyxar_core::Error::invalid_input("this video has no sound")),
        Standing::NothingSaid | Standing::Done => {
            Some(melyxar_core::Error::invalid_input("this video was listened to already"))
        }
    };
    if let Some(refused) = refused {
        return Err(refused.into());
    }

    let owned = state.clone();
    state
        .jobs()
        .clone()
        .start(JobKind::SubtitleOneVideo, priority, Some(source_id.to_string()), move |handle| async move {
            subtitle(&owned, source_id, &handle).await.map_err(|error| error.to_string())
        })
        .await
        .map_err(|error| match error {
            JobError::AlreadyUnderWay => {
                melyxar_core::Error::conflict("this video is being listened to already").into()
            }
            error => AppError::from(error),
        })
}

async fn subtitle(state: &AppState, source_id: MediaSourceId, handle: &JobHandle) -> Result<()> {
    // Let go of last, once the models are: the next in line needs their room.
    let asked = state.asked_videos().ask(source_id);
    if !asked.is_its_turn() {
        handle.at_step(JobStep::GivingWayToAnotherVideo).await;
        let mut stopped = handle.cancelled_when();
        tokio::select! {
            () = asked.its_turn() => {}
            _ = stopped.wait_for(|stopped| *stopped) => return Ok(()),
        }
    }

    // What a pass did while this one waited is not done again.
    if standing(state, source_id).await? == Standing::ToListen
        && let Some(ready) = speech::ready(state).await?
    {
        handle.at_step(JobStep::ListeningToSpeech).await;
        handle.size_up(0, 1).await;
        let mut listener = Listener::new(state, handle, JobStep::ListeningToSpeech, &ready).await?;
        let listened = listen_to_one(&mut listener, ready.wanted().by, source_id).await;
        // Whatever came of it: the model that translates needs their room, and
        // so does whoever is next.
        listener.let_go().await;
        if unless_stopped(listened)?.is_none() {
            return Ok(());
        }
    }
    if let Some(ready) = translation::ready(state).await?
        && let Some(file) = state.database().subtitle_awaiting_translation(source_id, &ready.wanted()).await?
    {
        handle.at_step(JobStep::TranslatingSubtitles).await;
        handle.size_up(0, 1).await;
        let mut translator = Translator::new(state, handle, &ready).await?;
        let translated = translate_one(&mut translator, &ready, source_id, &file).await;
        translator.let_go().await;
        unless_stopped(translated)?;
    }
    handle.advance(1).await;
    Ok(())
}
