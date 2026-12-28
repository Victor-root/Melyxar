//! Subtitles written by listening to a video.
//!
//! The administrator chooses a model among the few the server offers and has
//! it downloaded. A library of personal videos may then ask for its videos
//! that have no subtitle to be listened to, as one more of the upkeep's
//! readings: of a night, one video at a time, at the lowest priority there is,
//! and never while a film is being converted.
//!
//! What comes out is kept like a subtitle downloaded for the film, as a file
//! of the server's own and a track marked as generated, so the player offers
//! it with nothing new to learn and says it was not written by a person. A
//! video listened to again, because a better model was chosen or because its
//! file changed, keeps what it had until the new one is ready.

use std::path::{Path, PathBuf};

use melyxar_core::id::{MediaSourceId, TrackId};
use melyxar_core::job::JobStep;
use melyxar_core::library::Library;
use melyxar_core::media::{Generated, SubtitleDetails, SubtitleLayout, Track, TrackKind, normalise_language, usual_sound};
use melyxar_database::upkeep::WantedListening;
use melyxar_ffmpeg::{AskedToStop, FfmpegError};
use melyxar_jobs::JobHandle;
use melyxar_listening::{Aligner, Family, Heard, Models, RATE, READ_AT_ONCE, Recording, Voice, listen};
use melyxar_llama::{Question, Tool, Work};
use melyxar_metadata::model_files::Model;
use melyxar_metadata::speech_models;
use melyxar_subtitling::{cues_of, render, set_in_french};

use crate::attendant::{Attendant, FILES_LOST_AT_MOST, Halted, Needed};
use crate::models::{ModelStatus, Purpose, Refused, Shelf, Trouble};
use crate::{AppError, AppState, Result};

/// How much the model that writes the words down is given room for, in its own
/// units: half a minute of sound, and all that can be said in it.
const ROOM: u32 = 2_048;
/// What each model holds beside its own weight, in bytes, measured on a card
/// with a little over: those that write the words down, then the one that
/// places them.
const BESIDE_COHERE: u64 = 400 * 1024 * 1024;
const BESIDE_QWEN: u64 = 600 * 1024 * 1024;
const BESIDE_THE_PLACER: u64 = 1_650 * 1024 * 1024;

/// What the media tools say of a disk that is full.
const NO_ROOM_LEFT: &str = "No space left on device";

/// What the page of the models shows.
#[derive(Debug, Clone)]
pub struct Status {
    /// Whether the program that listens is on this machine.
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

/// The program the models run in, if it is on this machine.
pub fn tool(state: &AppState) -> Option<Tool> {
    Tool::discover(state.config().media_tools.llama_path.as_deref())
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

/// What listening needs, all of it there: the program, and the model chosen,
/// whole on the disk with the one that comes along with it.
pub struct Ready {
    tool: Tool,
    model: &'static Model,
    shelf: Shelf,
}

/// What listening needs, or nothing when any of it is missing.
pub async fn ready(state: &AppState) -> Result<Option<Ready>> {
    let shelf = Shelf::of(state, Purpose::Listening);
    let (Some(tool), Some(model)) = (tool(state), shelf.in_use().await?) else {
        return Ok(None);
    };
    Ok(Some(Ready { tool, model, shelf }))
}

impl Ready {
    /// The listening each video is to have.
    pub(crate) fn wanted(&self) -> WantedListening {
        WantedListening { by: self.model.id, good_enough: speech_models::as_good_as(self.model).collect() }
    }

    fn family(&self) -> Family {
        match self.model.id {
            speech_models::WIDE => Family::Qwen,
            _ => Family::Cohere,
        }
    }

    /// The model that writes the words down, then the one that places them.
    fn needed(&self) -> std::result::Result<[Needed; 2], AppError> {
        let [words, hearing, placer, placer_hearing] = self.model.files else {
            return Err(AppError::Domain(melyxar_core::Error::internal("a model that listens is made of four files")));
        };
        let needed = |id, model, hearing, work, beside| Needed {
            id,
            model: self.shelf.path_of(model),
            hearing: Some(self.shelf.path_of(hearing)),
            work,
            holds: model.bytes + hearing.bytes + beside,
            // What hears is on the card or is not, and is most of the model.
            worth: 100,
        };
        let beside = match self.family() {
            Family::Cohere => BESIDE_COHERE,
            Family::Qwen => BESIDE_QWEN,
        };
        Ok([
            needed(self.model.id, words, hearing, Work::Answering { room: ROOM }, beside),
            needed("qwen3_forced_aligner", placer, placer_hearing, Work::Reading { at_once: READ_AT_ONCE }, BESIDE_THE_PLACER),
        ])
    }
}

/// The two models, as `listen` asks them.
struct Both<'a>(Attendant<'a>);

impl Models for Both<'_> {
    type Error = Halted;

    async fn hear(&mut self, question: &Question) -> std::result::Result<Option<Vec<u8>>, Halted> {
        self.0.ask(0, question).await
    }

    async fn place(&mut self, question: &Question) -> std::result::Result<Option<Vec<u8>>, Halted> {
        self.0.ask(1, question).await
    }
}

/// Everything a job listens with, opened once for all it has to listen to.
pub(crate) struct Listener<'a> {
    state: &'a AppState,
    handle: &'a JobHandle,
    family: Family,
    aligner: Aligner,
    models: Both<'a>,
}

impl<'a> Listener<'a> {
    pub(crate) async fn new(
        state: &'a AppState,
        handle: &'a JobHandle,
        step: JobStep,
        ready: &Ready,
    ) -> Result<Self> {
        let [words, moments] = ready.needed()?;
        let placer = moments.model.clone();
        let aligner = tokio::task::spawn_blocking(move || Aligner::load(&placer))
            .await
            .map_err(|error| AppError::Domain(melyxar_core::Error::internal(error.to_string())))??;
        let attendant = Attendant::new(state, handle, step, ready.tool.clone(), [words, moments]).await?;
        Ok(Self { state, handle, family: ready.family(), aligner, models: Both(attendant) })
    }

    /// The same for a pass over a whole library.
    fn for_a_pass(self) -> Self {
        Self { models: Both(self.models.0.for_a_pass()), ..self }
    }

    /// Closes the models, their memory given back once this returns.
    pub(crate) async fn let_go(&mut self) {
        self.models.0.let_go().await;
    }

    /// Listens to one sound track of a file, the first when none is said, to
    /// its end.
    pub(crate) async fn listen_to(
        &mut self,
        file: &Path,
        stream: Option<u32>,
        voice: Voice,
    ) -> std::result::Result<Heard, Halted> {
        let tools = self.state.tools().ok_or_else(|| {
            AppError::Domain(melyxar_core::Error::dependency_missing("the media tools are missing"))
        })?;
        let scratch = Scratch::in_folder(&self.state.config().directories.speech_scratch()).await?;
        let asked_to_stop = AskedToStop::when(self.handle.cancelled_when());
        let setting_apart = melyxar_ffmpeg::voice::set_apart(tools, file, stream, RATE, &scratch.0, asked_to_stop);
        match self.models.0.while_unused(setting_apart).await {
            Ok(()) => {}
            Err(FfmpegError::GivenUp) => return Err(Halted::Stopped),
            // A disk that is away or full is no fault of the file.
            Err(error) if !file.exists() || error.to_string().contains(NO_ROOM_LEFT) => {
                return Err(Halted::Failed(error.into()));
            }
            Err(error) => return Err(Halted::Unfit(error.to_string())),
        }
        let mut recording = Recording::open(&scratch.0).await?;
        let handle = self.handle;
        listen(&mut recording, voice, self.family, &self.aligner, &mut self.models, |share| handle.element_at(share)).await
    }
}

/// The recording being listened to, removed when it goes out of scope, which
/// is also when a job called off drops the future holding it.
struct Scratch(PathBuf);

impl Scratch {
    async fn in_folder(folder: &Path) -> std::io::Result<Self> {
        tokio::fs::create_dir_all(folder).await?;
        Ok(Self(folder.join(format!("{}.sound", TrackId::new()))))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// Listens to the videos of a library that wait for it, as a job of its own.
/// Listening is one of the upkeep's readings, so it is started the way the
/// others are; this is what they call.
pub(crate) async fn listen_to_the_videos_of(
    state: &AppState,
    library: &Library,
    handle: &JobHandle,
) -> Result<usize> {
    let Some(ready) = ready(state).await? else {
        tracing::debug!(
            library = library.name,
            "no program or no model that listens here, so no video is listened to"
        );
        return Ok(0);
    };
    let database = state.database();
    let wanted = ready.wanted();
    let waiting = database.sources_awaiting_listening(library.id, &wanted).await?;
    if waiting.is_empty() {
        return Ok(0);
    }

    handle.at_step(JobStep::ListeningToSpeech).await;
    let already_done = database.count_listened_to(library.id, &wanted).await?;
    handle.size_up(already_done, waiting.len() as i64).await;

    let mut listener = Listener::new(state, handle, JobStep::ListeningToSpeech, &ready).await?.for_a_pass();
    let mut listened = 0;
    let mut fell_over = Vec::new();
    for source_id in waiting {
        // Asked for by itself since this pass began, and done.
        if !database.sources_awaiting_listening(library.id, &wanted).await?.contains(&source_id) {
            handle.advance(1).await;
            continue;
        }
        let listening = listen_to_one(&mut listener, wanted.by, source_id);
        let Some(listening) = state.asked_videos().unless_asked(source_id, listening).await else {
            listener.let_go().await;
            handle.advance(1).await;
            continue;
        };
        match listening {
            Ok(lines) => {
                listened += 1;
                tracing::debug!(library = library.name, lines, "a video was listened to");
            }
            // Called off: the video stays waiting, and is not a fault.
            Err(Halted::Stopped) => break,
            // A program that does not work will not work for the next one
            // either: the rest waits for the next pass.
            Err(error @ Halted::Broken(_)) => {
                tracing::warn!(library = library.name, %error, "nothing can be listened to here, so this pass stops");
                break;
            }
            Err(error @ Halted::FellOver(_)) => {
                tracing::warn!(library = library.name, %error, "a video could not be listened to");
                fell_over.push(source_id);
                if listened == 0 && fell_over.len() >= FILES_LOST_AT_MOST {
                    break;
                }
            }
            // Left waiting for the next pass. Only what is wrong with the video
            // itself counts against it.
            Err(error) => {
                tracing::warn!(library = library.name, %error, "a video could not be listened to");
                if matches!(error, Halted::Unfit(_)) {
                    database.note_failed_listening(source_id, wanted.by).await?;
                }
            }
        }
        handle.advance(1).await;
    }
    listener.let_go().await;
    if listened > 0 {
        // The model does work, so it is these videos that do not.
        for source_id in fell_over {
            database.note_failed_listening(source_id, wanted.by).await?;
        }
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

/// Listens to one video and keeps what it hears as one more subtitle of it, in
/// place of what was heard before. Answers how many lines there are, nought
/// when nothing was said.
pub(crate) async fn listen_to_one(
    listener: &mut Listener<'_>,
    by: &str,
    source_id: MediaSourceId,
) -> std::result::Result<usize, Halted> {
    let state = listener.state;
    let database = state.database();
    let source = crate::playable_file(database, source_id).await?;
    let name = source.path.file_name().map(|name| name.to_string_lossy().into_owned());
    listener.handle.now_working_on(name.as_deref()).await;
    // The one the player takes when nobody asks for another.
    let tracks = database.tracks_of_source(source_id).await?;
    let stream = usual_sound(&tracks).and_then(|(track, _)| u32::try_from(track.stream_index).ok());

    let started = std::time::Instant::now();
    let heard = listener.listen_to(&source.path, stream, Voice::Speaking).await?;
    // A subtitle with holes in it is worth having, one that is mostly holes is
    // not.
    if 2 * heard.lost > heard.pieces {
        return Err(Halted::FellOver(format!("{} pieces lost out of {}", heard.lost, heard.pieces)));
    }
    let mut cues = cues_of(&heard.words);
    if heard.language == Some("fr") {
        cues.iter_mut().for_each(|cue| cue.text = set_in_french(&cue.text));
    }
    tracing::debug!(
        video = %source.path.display(),
        lines = cues.len(),
        language = heard.language,
        pieces = heard.pieces,
        lost = heard.lost,
        unplaced = heard.unplaced,
        took_seconds = started.elapsed().as_secs(),
        "a video was heard to its end"
    );

    let folder = state.config().directories.downloaded_subtitles();
    let track = (!cues.is_empty()).then(|| {
        let id = TrackId::new();
        let language = heard.language.map(normalise_language);
        generated_track(id, source_id, Generated::Heard, language, &file_of(id))
    });
    if let Some(track) = &track {
        tokio::fs::create_dir_all(&folder).await?;
        tokio::fs::write(folder.join(file_of(track.id)), render(&cues).as_bytes()).await?;
    }
    match database.store_listening(source_id, by, cues.len(), track.as_ref()).await {
        Ok(taken) => {
            for (old, file) in taken {
                crate::online_subtitles::delete_the_files(state, old, &file).await;
            }
            Ok(cues.len())
        }
        Err(error) => {
            // The file is nobody's if its track was not written.
            if let Some(track) = &track {
                let _ = tokio::fs::remove_file(folder.join(file_of(track.id))).await;
            }
            Err(error.into())
        }
    }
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

        let tool = directory.path().join("llama-server");
        std::fs::write(&tool, "#!/bin/sh\n").expect("written");
        let config = melyxar_config::Config {
            media_tools: melyxar_config::MediaToolsConfig { llama_path: Some(tool) },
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
