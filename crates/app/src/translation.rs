//! Subtitles written by listening, translated.
//!
//! The administrator chooses a language and has a model downloaded. A task of
//! its own then translates, of a night or when somebody asks, the subtitles
//! that listening wrote in another language. The translation is kept as one
//! more subtitle of the video, said to be one, so the player offers both and
//! the person watching picks.
//!
//! The model runs in a program apart, opened once for all the videos of a
//! pass, on a graphics card when there is one with the room for it. It stands
//! aside while a film is being converted, and gives back what memory it holds.

use std::path::PathBuf;

use melyxar_core::id::{MediaSourceId, TrackId};
use melyxar_core::job::JobStep;
use melyxar_core::library::Library;
use melyxar_core::media::{Generated, normalise_language};
use melyxar_database::upkeep::WantedTranslation;
use melyxar_jobs::JobHandle;
use melyxar_metadata::model_files::Model;
use melyxar_metadata::translation_models;
use melyxar_subtitling::{parse, render};
use melyxar_translate::{Answers, Card, Engine, Language, Message, Options, Tool, language, translate};

use crate::models::{ModelStatus, Purpose, Refused, Shelf, Trouble};
use crate::speech::{file_of, generated_track};
use crate::{AppError, AppState, Result, giving_way};

/// How many videos are asked for at a time. They are translated one after the
/// other.
const IN_ONE_BATCH: i64 = 50;

/// What a model needs on a card beside its own weight, in mebibytes: what it
/// has been told so far, and room to work.
const BESIDE_THE_MODEL: u64 = 700;
/// The least of a model worth putting on a card, in per cent of what it needs.
/// Below it, going back and forth costs more than the card saves.
const WORTH_A_CARD: u64 = 60;

/// How many questions in a row the program may fall over before it is taken
/// for broken: a sentence is asked for twice, so two sentences.
const LOST_AT_MOST: usize = 4;

/// What the page of the translation shows.
#[derive(Debug, Clone)]
pub struct Status {
    /// Whether the program that translates is on this machine.
    pub tool_found: bool,
    /// The language subtitles are translated into, in two letters, once one
    /// has been chosen.
    pub language: Option<&'static str>,
    /// The model in use, once one has been chosen and is on the disk.
    pub chosen: Option<&'static str>,
    pub models: Vec<ModelStatus>,
}

/// Everything a translation needs, all of it there: the program, a model whole
/// on the disk, and a language to translate into.
pub struct Ready {
    tool: Tool,
    model: &'static Model,
    path: PathBuf,
    into: Language,
}

impl Ready {
    /// The translation each subtitle is to have.
    pub(crate) fn wanted(&self) -> WantedTranslation {
        WantedTranslation {
            language: normalise_language(self.into.code),
            good_enough: translation_models::as_good_as(self.model).collect(),
        }
    }
}

fn tool(state: &AppState) -> Option<Tool> {
    Tool::discover(state.config().media_tools.llama_path.as_deref())
}

pub async fn status(state: &AppState) -> Result<Status> {
    let shelf = Shelf::of(state, Purpose::Translating);
    Ok(Status {
        tool_found: tool(state).is_some(),
        language: chosen_language(state).await?.map(|language| language.code),
        chosen: shelf.in_use().await?.map(|model| model.id),
        models: shelf.status().await?,
    })
}

async fn chosen_language(state: &AppState) -> Result<Option<Language>> {
    Ok(state.database().translation().await?.language.as_deref().and_then(language))
}

/// What translating needs, or nothing when any of it is missing. Nothing waits
/// for what is not there: the task counts nought rather than a queue nothing
/// will empty.
pub async fn ready(state: &AppState) -> Result<Option<Ready>> {
    let shelf = Shelf::of(state, Purpose::Translating);
    let (Some(tool), Some(model), Some(into)) =
        (tool(state), shelf.in_use().await?, chosen_language(state).await?)
    else {
        return Ok(None);
    };
    Ok(Some(Ready { tool, model, path: shelf.path_of(model), into }))
}

/// Chooses the language subtitles are translated into, or none.
pub async fn set_language(state: &AppState, code: Option<&str>) -> std::result::Result<(), Trouble> {
    let chosen = match code {
        None => None,
        Some(code) => Some(language(code).ok_or(Trouble::Refused(Refused::UnknownLanguage))?),
    };
    state.database().set_translation_language(chosen.map(|language| language.code)).await?;
    Ok(())
}

/// Why a translation went no further.
#[derive(Debug, thiserror::Error)]
enum Halted {
    /// The job was stopped, which is no fault.
    #[error("stopped")]
    Stopped,
    /// The program does not work here, for this video or for any other.
    #[error(transparent)]
    Broken(#[from] melyxar_translate::Error),
    /// This one subtitle could not be read or kept.
    #[error(transparent)]
    Failed(#[from] AppError),
}

impl From<std::io::Error> for Halted {
    fn from(error: std::io::Error) -> Self {
        Self::Failed(error.into())
    }
}

impl From<melyxar_database::DatabaseError> for Halted {
    fn from(error: melyxar_database::DatabaseError) -> Self {
        Self::Failed(error.into())
    }
}

/// The model as a pass over a library uses it: opened when the first sentence
/// needs it, let go of whenever a film is being converted, and moved to the
/// processor for good if the card fails it.
struct Translator<'a> {
    state: &'a AppState,
    handle: &'a JobHandle,
    ready: &'a Ready,
    threads: usize,
    card: Option<Card>,
    open: Option<Engine>,
    /// How many questions in a row the program fell over.
    lost_in_a_row: usize,
}

impl<'a> Translator<'a> {
    async fn new(state: &'a AppState, handle: &'a JobHandle, ready: &'a Ready) -> Result<Self> {
        let needed = ready.model.bytes / (1024 * 1024) + BESIDE_THE_MODEL;
        let card = ready
            .tool
            .cards()
            .await
            .into_iter()
            .filter(|card| card.free_mebibytes * 100 >= needed * WORTH_A_CARD)
            .max_by_key(|card| card.free_mebibytes);
        Ok(Self {
            state,
            handle,
            ready,
            threads: crate::speech::threads(state).await?,
            card,
            open: None,
            lost_in_a_row: 0,
        })
    }

    async fn answer_now(&mut self, conversation: &[Message]) -> std::result::Result<String, melyxar_translate::Error> {
        let engine = match &mut self.open {
            Some(engine) => engine,
            None => {
                let options = Options { model: &self.ready.path, threads: self.threads, card: self.card.as_ref() };
                tracing::info!(
                    model = self.ready.model.id,
                    on = self.card.as_ref().map_or("the processor", |card| card.name.as_str()),
                    "translation: the model is being opened"
                );
                self.open.insert(Engine::open(&self.ready.tool, options).await?)
            }
        };
        engine.answer(conversation).await
    }
}

impl Answers for Translator<'_> {
    type Error = Halted;

    async fn answer(&mut self, conversation: &[Message]) -> std::result::Result<String, Halted> {
        loop {
            if self.handle.is_cancelled() {
                return Err(Halted::Stopped);
            }
            if giving_way::is_a_film_being_converted(self.state).await {
                self.open = None;
                giving_way::until_the_film_is_over(self.state, self.handle, JobStep::TranslatingSubtitles).await;
                continue;
            }
            let mut stopped = self.handle.cancelled_when();
            let answered = tokio::select! {
                answered = self.answer_now(conversation) => answered,
                _ = stopped.wait_for(|stopped| *stopped) => return Err(Halted::Stopped),
            };
            match answered {
                Ok(answer) => {
                    self.lost_in_a_row = 0;
                    return Ok(answer);
                }
                // It is the question it will not have, not the program that is
                // broken: this one gets no answer.
                Err(melyxar_translate::Error::Refused(why)) => {
                    tracing::debug!(why, "translation: a question was refused");
                    return Ok(String::new());
                }
                Err(error) => {
                    let was_open = self.open.take().is_some();
                    if let Some(card) = self.card.take() {
                        tracing::warn!(
                            card = card.name, %error,
                            "translation: the graphics card failed, so it goes on on the processor"
                        );
                        continue;
                    }
                    // One that will not even open works for nobody. One that
                    // falls over a sentence is started again for the next, or
                    // that sentence would stop every pass at the same place;
                    // unless it falls over all of them.
                    self.lost_in_a_row += 1;
                    if !was_open || self.lost_in_a_row > LOST_AT_MOST {
                        return Err(error.into());
                    }
                    tracing::warn!(%error, "translation: the program fell over a sentence and is started again");
                    return Ok(String::new());
                }
            }
        }
    }
}

/// Translates the subtitles of a library that listening wrote and that wait
/// for it, as a job of its own. Translating is one of the upkeep's readings,
/// so it is started the way the others are; this is what they call.
pub(crate) async fn translate_the_subtitles_of(
    state: &AppState,
    library: &Library,
    handle: &JobHandle,
) -> Result<usize> {
    let Some(ready) = ready(state).await? else {
        tracing::debug!(library = library.name, "no model or no language to translate with here, so nothing is translated");
        return Ok(0);
    };
    let database = state.database();
    let wanted = ready.wanted();
    let waiting = database.count_awaiting_translation(library.id, &wanted).await?;
    if waiting == 0 {
        return Ok(0);
    }

    handle.at_step(JobStep::TranslatingSubtitles).await;
    // Counted as itself in per cent when it is the only one, which is a long
    // time on one video with nothing to show.
    handle.size_up(0, waiting).await;

    let mut translator = Translator::new(state, handle, &ready).await?;
    let mut translated = 0;
    let mut still_waiting = waiting;
    'pass: loop {
        let batch = database.subtitles_awaiting_translation(library.id, &wanted, IN_ONE_BATCH).await?;
        if batch.is_empty() {
            break;
        }
        for (source_id, file) in batch {
            if handle.is_cancelled() {
                break 'pass;
            }
            if let Ok(source) = crate::playable_file(database, source_id).await {
                let name = source.path.file_name().map(|name| name.to_string_lossy().into_owned());
                handle.now_working_on(name.as_deref()).await;
            }
            match translate_one(&mut translator, source_id, &file).await {
                Ok(lines) => {
                    translated += 1;
                    tracing::debug!(library = library.name, lines, "a subtitle was translated");
                }
                Err(Halted::Stopped) => break 'pass,
                // A program that does not work will not work for the next one
                // either: the rest waits for the next pass.
                Err(error @ Halted::Broken(_)) => {
                    tracing::warn!(library = library.name, %error, "nothing can be translated here, so this pass stops");
                    break 'pass;
                }
                // Left waiting, said once, and the pass says it is stuck if
                // nothing moves: a translation that could not happen is not an
                // answer about the file.
                Err(Halted::Failed(error)) => {
                    tracing::warn!(library = library.name, %error, "a subtitle could not be translated");
                }
            }
            handle.advance(1).await;
        }
        let left = database.count_awaiting_translation(library.id, &wanted).await?;
        if left >= still_waiting {
            tracing::warn!(
                library = library.name,
                left,
                "subtitles are left that could not be translated, so this pass stops"
            );
            break;
        }
        still_waiting = left;
    }
    if translated > 0 {
        tracing::info!(library = library.name, videos = translated, "the subtitles of this library were translated");
    }
    Ok(translated)
}

/// Translates the subtitle kept in `file` and keeps the result as one more
/// subtitle of the video, in place of the translation it had. Answers how many
/// lines there are, nought when there was nothing to translate.
async fn translate_one(
    translator: &mut Translator<'_>,
    source_id: MediaSourceId,
    file: &str,
) -> std::result::Result<usize, Halted> {
    let (state, handle, ready) = (translator.state, translator.handle, translator.ready);
    let folder = state.config().directories.downloaded_subtitles();
    let heard = tokio::fs::read(folder.join(file)).await?;
    let cues = parse(&String::from_utf8_lossy(&heard));

    let started = std::time::Instant::now();
    let done = translate(&cues, ready.into, translator, |share| handle.element_at(share)).await?;
    tracing::debug!(
        file,
        sentences = done.sentences,
        unchanged = done.unchanged,
        given_up = done.given_up,
        took_seconds = started.elapsed().as_secs(),
        "translation: a subtitle went through the model"
    );

    let into = normalise_language(ready.into.code);
    // Nothing said, or said in that very language already: a second track with
    // the same words in it is one too many. And one left mostly in the language
    // it was heard in is no translation.
    let mostly_given_up = 2 * done.given_up > done.sentences;
    if mostly_given_up {
        tracing::warn!(file, "most of a subtitle could not be translated, so no translation of it is kept");
    }
    let track = (done.sentences > 0 && !done.was_already_there() && !mostly_given_up).then(|| {
        let id = TrackId::new();
        generated_track(id, source_id, Generated::Translated, Some(into.clone()), &file_of(id))
    });
    if let Some(track) = &track {
        tokio::fs::write(folder.join(file_of(track.id)), render(&done.cues).as_bytes()).await?;
    }
    match state.database().store_translation(source_id, &into, ready.model.id, track.as_ref()).await {
        Ok(taken) => {
            for (old, file) in taken {
                crate::online_subtitles::delete_the_files(state, old, &file).await;
            }
        }
        Err(error) => {
            // The file is nobody's if its track was not written.
            if let Some(track) = &track {
                let _ = tokio::fs::remove_file(folder.join(file_of(track.id))).await;
            }
            return Err(error.into());
        }
    }
    Ok(if track.is_some() { done.cues.len() } else { 0 })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::choose;
    use crate::models::tests::put_on_the_disk;
    use crate::speech::tests::a_server;

    #[tokio::test]
    async fn a_language_is_chosen_among_those_offered_and_can_be_none() {
        let (_directory, state) = a_server().await;
        assert_eq!(status(&state).await.expect("read").language, None);
        assert!(matches!(set_language(&state, Some("xx")).await, Err(Trouble::Refused(Refused::UnknownLanguage))));
        set_language(&state, Some("fr")).await.expect("chosen");
        assert_eq!(status(&state).await.expect("read").language, Some("fr"));
        set_language(&state, None).await.expect("none");
        assert_eq!(status(&state).await.expect("read").language, None);
    }

    #[tokio::test]
    async fn nothing_waits_for_a_translation_that_lacks_anything_it_needs() {
        let (directory, state) = a_server().await;
        assert!(ready(&state).await.expect("read").is_none());
        put_on_the_disk(&Shelf::of(&state, Purpose::Translating), "hy_mt3_1_8b");
        choose(&state, Purpose::Translating, Some("hy_mt3_1_8b")).await.expect("chosen");
        set_language(&state, Some("de")).await.expect("chosen");
        assert!(ready(&state).await.expect("read").is_none(), "the program is not on this machine");

        let program = directory.path().join("llama-server");
        std::fs::write(&program, "").expect("written");
        let config = melyxar_config::Config {
            media_tools: melyxar_config::MediaToolsConfig { llama_path: Some(program), ..Default::default() },
            directories: state.config().directories.clone(),
            ..melyxar_config::Config::default()
        };
        let state = AppState::new(config, state.database().clone(), None, None);
        let ready = ready(&state).await.expect("read").expect("everything is there");
        assert_eq!(
            ready.wanted(),
            WantedTranslation { language: "ger".into(), good_enough: vec!["hy_mt3_1_8b", "hy_mt3_7b"] }
        );
    }
}
