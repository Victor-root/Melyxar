//! Subtitles written by listening to a video: the models, and the listening.
//!
//! The administrator chooses a model among the few the server offers and has
//! it downloaded, as a job like any other so the page shows how far it has
//! got. A library of personal videos may then ask for its videos that have no
//! subtitle to be listened to, as one more of the upkeep's readings: of a
//! night, one video at a time, at the lowest priority there is.
//!
//! What comes out is kept like a subtitle downloaded for the film, as a file
//! of the server's own and a track marked as generated, so the player offers
//! it with nothing new to learn and says it was not written by a person.

use std::path::PathBuf;

use melyxar_core::id::{MediaSourceId, TrackId};
use melyxar_core::job::JobStep;
use melyxar_core::library::Library;
use melyxar_core::media::{Generated, SubtitleDetails, SubtitleLayout, Track, TrackKind, normalise_language};
use melyxar_ffmpeg::speech::{Listener, SpeechTool, listen};
use melyxar_ffmpeg::{AskedToStop, FfmpegError};
use melyxar_jobs::JobHandle;

use crate::models::{ModelStatus, Purpose, Refused, Shelf, Trouble};
use crate::{AppError, AppState, Result};

/// How many videos are asked for at a time. They are listened to one after the
/// other: the largest model holds a few gigabytes in memory while it listens.
const IN_ONE_BATCH: i64 = 50;

/// What the page of the models shows.
#[derive(Debug, Clone)]
pub struct Status {
    /// Whether the tool that listens is on this machine.
    pub tool_found: bool,
    /// The model in use, once one has been chosen and is on the disk.
    pub chosen: Option<&'static str>,
    pub effort: Effort,
    pub models: Vec<ModelStatus>,
}

/// How much of the processor listening takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effort {
    /// Half of it, so the rest is left for whoever is watching something.
    Quiet,
    /// Three quarters of it.
    Balanced,
    /// All of it. Whoever is watching something feels it.
    Maximum,
}

impl Effort {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Quiet => "quiet",
            Self::Balanced => "balanced",
            Self::Maximum => "maximum",
        }
    }

    pub fn parse(word: &str) -> Option<Self> {
        [Self::Quiet, Self::Balanced, Self::Maximum]
            .into_iter()
            .find(|effort| effort.as_str() == word)
    }

    /// How many processor threads listening takes on a machine that has
    /// `available`. Past a point more threads do not make a model faster, so
    /// the quiet one stops at eight and the others at twelve.
    pub fn threads(self, available: usize) -> usize {
        match self {
            Self::Quiet => (available / 2).clamp(1, 8),
            Self::Balanced => (available * 3 / 4).clamp(1, 12),
            Self::Maximum => available.clamp(1, 12),
        }
    }
}

/// The tool that listens, if it is on this machine.
pub fn tool(state: &AppState) -> Option<SpeechTool> {
    SpeechTool::discover(state.config().media_tools.whisper_path.as_deref())
}

/// What the page shows: the tool, the model in use and each model's state.
pub async fn status(state: &AppState) -> Result<Status> {
    let shelf = Shelf::of(state, Purpose::Listening);
    Ok(Status {
        tool_found: tool(state).is_some(),
        chosen: shelf.in_use().await?.map(|model| model.id),
        effort: effort(state).await?,
        models: shelf.status().await?,
    })
}

/// How much of the processor listening takes. The usual one if what is kept
/// is a word this version does not know.
pub async fn effort(state: &AppState) -> Result<Effort> {
    Ok(Effort::parse(&state.database().speech_effort().await?).unwrap_or(Effort::Quiet))
}

/// Chooses how much of the processor listening takes.
pub async fn set_effort(state: &AppState, word: &str) -> std::result::Result<(), Trouble> {
    let effort = Effort::parse(word).ok_or(Trouble::Refused(Refused::UnknownEffort))?;
    state.database().set_speech_effort(effort.as_str()).await?;
    Ok(())
}

/// How many threads of this processor heavy work takes, by the effort chosen.
pub(crate) async fn threads(state: &AppState) -> Result<usize> {
    let available = std::thread::available_parallelism().map_or(2, usize::from);
    Ok(effort(state).await?.threads(available))
}

/// What listening needs, all of it there: the tool, and the model chosen,
/// whole on the disk. Nothing when any is missing.
pub struct Ready {
    pub tool: SpeechTool,
    pub model: PathBuf,
}

pub async fn ready(state: &AppState) -> Result<Option<Ready>> {
    let shelf = Shelf::of(state, Purpose::Listening);
    let (Some(tool), Some(model)) = (tool(state), shelf.in_use().await?) else {
        return Ok(None);
    };
    Ok(Some(Ready { tool, model: shelf.path_of(model) }))
}

/// Starts listening to the videos of a library that nobody has listened to,
/// as a job of its own. Listening is one of the upkeep's readings, so it is
/// started the way the others are; this is what they call.
pub(crate) async fn listen_to_the_videos_of(
    state: &AppState,
    library: &Library,
    handle: &JobHandle,
) -> Result<usize> {
    let Some(ready) = ready(state).await? else {
        tracing::debug!(
            library = library.name,
            "no tool or no model that listens here, so no video is listened to"
        );
        return Ok(0);
    };
    let Some(tools) = state.tools() else {
        return Ok(0);
    };
    let database = state.database();
    let waiting = database.count_awaiting_speech(library.id).await?;
    if waiting == 0 {
        return Ok(0);
    }

    handle.at_step(JobStep::ListeningToSpeech).await;
    let already_done = database.count_with_speech(library.id).await?;
    handle.size_up(already_done, waiting).await;
    let threads = threads(state).await?;

    let mut listened = 0;
    let mut still_waiting = waiting;
    loop {
        if handle.is_cancelled() {
            break;
        }
        let batch = database.sources_awaiting_speech(library.id, IN_ONE_BATCH).await?;
        if batch.is_empty() {
            break;
        }
        for source_id in batch {
            if handle.is_cancelled() {
                break;
            }
            if let Ok(source) = crate::playable_file(database, source_id).await {
                let name = source.path.file_name().map(|name| name.to_string_lossy().into_owned());
                handle.now_working_on(name.as_deref()).await;
            }
            let asked_to_stop = AskedToStop::when(handle.cancelled_when());
            match listen_to_one(state, tools, &ready, source_id, threads, asked_to_stop, handle).await {
                Ok(lines) => {
                    listened += 1;
                    tracing::debug!(library = library.name, lines, "a video was listened to");
                }
                // Called off: the video stays waiting, and is not a fault.
                Err(AppError::MediaTools(FfmpegError::GivenUp)) => {}
                // Left waiting too, said once, and the pass says it is stuck
                // if nothing moves: a reading that could not happen is not an
                // answer about the file.
                Err(error) => tracing::warn!(
                    library = library.name,
                    %error,
                    "a video could not be listened to"
                ),
            }
            handle.advance(1).await;
        }
        let left = database.count_awaiting_speech(library.id).await?;
        if left >= still_waiting {
            tracing::warn!(
                library = library.name,
                left,
                "videos are left that could not be listened to, so this pass stops"
            );
            break;
        }
        still_waiting = left;
    }
    if listened > 0 {
        tracing::info!(library = library.name, videos = listened, "the videos of this library were listened to");
    }
    Ok(listened)
}

/// The file a subtitle the server wrote is kept in.
pub(crate) fn file_of(id: TrackId) -> String {
    format!("{id}.srt")
}

/// The track of a subtitle that nobody wrote, kept in a file of the server's
/// own, so the player offers it like one downloaded and says where it came from.
pub(crate) fn generated_track(
    id: TrackId,
    source_id: MediaSourceId,
    how: Generated,
    language: Option<String>,
    file: &str,
) -> Track {
    Track {
        id,
        source_id,
        stream_index: 0,
        language,
        title: None,
        is_default: false,
        is_forced: false,
        kind: TrackKind::Subtitle(SubtitleDetails {
            codec: "subrip".to_string(),
            layout: SubtitleLayout::Text,
            is_hearing_impaired: false,
            generated: Some(how),
            is_external: true,
            external_relative_path: None,
            downloaded_file: Some(file.to_string()),
        }),
    }
}

/// Listens to one video and keeps what it hears as one more subtitle of it.
/// Answers how many lines there are, nought when nothing was said.
async fn listen_to_one(
    state: &AppState,
    tools: &melyxar_ffmpeg::ToolPaths,
    ready: &Ready,
    source_id: MediaSourceId,
    threads: usize,
    asked_to_stop: AskedToStop,
    handle: &JobHandle,
) -> Result<usize> {
    let database = state.database();
    let source = crate::playable_file(database, source_id).await?;
    let directories = &state.config().directories;
    tokio::fs::create_dir_all(directories.speech_scratch()).await?;

    let heard = listen(
        tools,
        Listener { tool: &ready.tool, model: &ready.model, threads },
        &source.path,
        &directories.speech_scratch(),
        asked_to_stop,
        |fraction| handle.element_at(fraction),
    )
    .await?;

    if heard.lines == 0 {
        database.store_speech(source_id, 0).await?;
        return Ok(0);
    }

    let track_id = TrackId::new();
    let file = file_of(track_id);
    let folder = directories.downloaded_subtitles();
    tokio::fs::create_dir_all(&folder).await?;
    tokio::fs::write(folder.join(&file), heard.subrip.as_bytes()).await?;

    let language = heard.language.as_deref().map(normalise_language);
    let track = generated_track(track_id, source_id, Generated::Heard, language, &file);
    let kept = async {
        database.add_downloaded_subtitle(source_id, &track).await?;
        database.store_speech(source_id, heard.lines).await
    }
    .await;
    if let Err(error) = kept {
        // The file is nobody's if its track was not written.
        let _ = tokio::fs::remove_file(folder.join(&file)).await;
        return Err(error.into());
    }
    Ok(heard.lines)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) async fn a_server() -> (tempfile::TempDir, AppState) {
        let directory = tempfile::tempdir().expect("temporary directory");
        let config = melyxar_config::Config {
            directories: melyxar_config::Directories {
                data: directory.path().join("data"),
                cache: directory.path().join("cache"),
                transcodes: directory.path().join("cache/transcodes"),
                ..Default::default()
            },
            ..melyxar_config::Config::default()
        };
        crate::startup::prepare_directories(&config).expect("directories prepared");
        let database = melyxar_database::Database::open_in_memory().await.expect("database opens");
        (directory, AppState::new(config, database, None, None))
    }

    #[tokio::test]
    async fn the_tool_is_found_where_the_configuration_says() {
        let (directory, state) = a_server().await;
        assert!(!status(&state).await.expect("read").tool_found);

        let tool = directory.path().join("whisper-cli");
        std::fs::write(&tool, "#!/bin/sh\n").expect("written");
        let config = melyxar_config::Config {
            media_tools: melyxar_config::MediaToolsConfig { whisper_path: Some(tool), ..Default::default() },
            directories: state.config().directories.clone(),
            ..melyxar_config::Config::default()
        };
        let database = melyxar_database::Database::open_in_memory().await.expect("database opens");
        let configured = AppState::new(config, database, None, None);
        assert!(super::tool(&configured).is_some());
        assert!(status(&configured).await.expect("read").tool_found);
    }

    #[test]
    fn each_effort_takes_its_share_of_the_processor_and_never_less_than_one_thread() {
        for effort in [Effort::Quiet, Effort::Balanced, Effort::Maximum] {
            assert_eq!(effort.threads(1), 1, "{effort:?}");
        }
        assert_eq!(Effort::Quiet.threads(12), 6);
        assert_eq!(Effort::Balanced.threads(12), 9);
        assert_eq!(Effort::Maximum.threads(12), 12);
        assert_eq!(Effort::Quiet.threads(64), 8, "more threads do not make a model faster");
        assert_eq!(Effort::Maximum.threads(64), 12);
    }

    #[test]
    fn an_effort_is_known_by_its_word_and_only_by_it() {
        for effort in [Effort::Quiet, Effort::Balanced, Effort::Maximum] {
            assert_eq!(Effort::parse(effort.as_str()), Some(effort));
        }
        assert_eq!(Effort::parse("frantic"), None);
    }
}
