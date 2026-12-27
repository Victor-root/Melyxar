//! The models a job has open, and what becomes of them along the way.
//!
//! Listening and translating both run models in a program apart, for minutes
//! or hours at a time, and what can happen to a model in the meantime is the
//! same for both. It is opened when first needed, on a graphics card that has
//! the room for it, else on the processor. It is let go of whenever a film is
//! being converted, and opened again after. A card that fails it is not trusted
//! again, and it goes on on the processor. A question it falls over is left
//! without an answer and it is started again for the next, until it falls over
//! too many in a row. This is that, once: what is asked belongs to whoever
//! asks.

use std::path::PathBuf;

use melyxar_core::job::JobStep;
use melyxar_jobs::JobHandle;
use melyxar_llama::{Engine, Options, Question, Tool, Work};

use crate::room_on_cards::{self, Held};
use crate::{AppError, AppState, Result, giving_way};

/// How many questions in a row a model may fall over before the file they are
/// about is left.
const LOST_AT_MOST: usize = 4;
/// How many files in a row it may fall over, having done none, before it is
/// taken for broken.
pub(crate) const FILES_LOST_AT_MOST: usize = 3;

/// A mebibyte, what the memory of a card is counted in.
const MEBIBYTE: u64 = 1024 * 1024;

/// Why a job went no further.
#[derive(Debug, thiserror::Error)]
pub(crate) enum Halted {
    /// It was stopped, which is no fault.
    #[error("stopped")]
    Stopped,
    /// The program does not even start here, for this file or for any other.
    #[error(transparent)]
    Broken(melyxar_llama::Error),
    /// The program starts, and has no answer to what it is asked about this
    /// file: the fault is with the file if it does better with another.
    #[error("the model had no answer: {0}")]
    FellOver(String),
    /// Nothing can be made of this file, however many times it is tried.
    #[error("{0}")]
    Unfit(String),
    /// Something else went wrong, this time.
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

/// A model a job needs, and what it takes to open it.
pub(crate) struct Needed {
    /// The word it is known by, for the journal.
    pub(crate) id: &'static str,
    pub(crate) model: PathBuf,
    /// The part of it that hears, for one that does.
    pub(crate) hearing: Option<PathBuf>,
    pub(crate) work: Work,
    /// What it holds in memory once it works, in bytes.
    pub(crate) holds: u64,
    /// The least of that worth having on a card, in per cent. Part of a model
    /// can be left to the processor, and below a point it is better there
    /// whole: going back and forth costs more than the card saves.
    pub(crate) worth: u64,
}

struct Attended {
    needed: Needed,
    open: Option<Open>,
    /// Whether it was last opened on a card.
    on_a_card: bool,
    /// Whether no card has failed it yet.
    trusts_cards: bool,
    /// How many questions in a row it fell over.
    lost_in_a_row: usize,
}

struct Open {
    engine: Engine,
    /// The room it takes on a card, for as long as it is open.
    _held: Option<Held>,
}

/// The models of one job.
pub(crate) struct Attendant<'a> {
    state: &'a AppState,
    handle: &'a JobHandle,
    /// The step the job is at when it is not waiting for a film to be over.
    step: JobStep,
    tool: Tool,
    threads: usize,
    models: Vec<Attended>,
}

impl<'a> Attendant<'a> {
    pub(crate) async fn new(
        state: &'a AppState,
        handle: &'a JobHandle,
        step: JobStep,
        tool: Tool,
        needed: impl IntoIterator<Item = Needed>,
    ) -> Result<Self> {
        let threads = crate::speech::threads(state).await?;
        let models = needed
            .into_iter()
            .map(|needed| Attended { needed, open: None, on_a_card: false, trusts_cards: true, lost_in_a_row: 0 })
            .collect();
        Ok(Self { state, handle, step, tool, threads, models })
    }

    /// The answer of one of the models, in the order they were given. Nothing
    /// when it cannot answer this question and may answer the next.
    pub(crate) async fn ask(&mut self, which: usize, question: &Question) -> std::result::Result<Option<Vec<u8>>, Halted> {
        loop {
            if self.handle.is_cancelled() {
                return Err(Halted::Stopped);
            }
            if giving_way::is_a_film_being_converted(self.state).await {
                self.models.iter_mut().for_each(|model| model.open = None);
                giving_way::until_the_film_is_over(self.state, self.handle, self.step).await;
                continue;
            }
            let mut stopped = self.handle.cancelled_when();
            let answered = tokio::select! {
                answered = self.models[which].answer(&self.tool, self.threads, question) => answered,
                _ = stopped.wait_for(|stopped| *stopped) => return Err(Halted::Stopped),
            };
            let model = &mut self.models[which];
            let error = match answered {
                Ok(answer) => {
                    model.lost_in_a_row = 0;
                    return Ok(Some(answer));
                }
                // It is the question it will not have, not the program that is
                // broken: this one gets no answer.
                Err(melyxar_llama::Error::Refused(why)) => {
                    tracing::debug!(model = model.needed.id, why, "a question was refused by the model");
                    return Ok(None);
                }
                Err(error) => error,
            };
            let was_open = model.open.take().is_some();
            if model.on_a_card {
                tracing::warn!(
                    model = model.needed.id, %error,
                    "the model failed on a graphics card, so it goes on on the processor"
                );
                model.trusts_cards = false;
                continue;
            }
            if !was_open {
                return Err(Halted::Broken(error));
            }
            model.lost_in_a_row += 1;
            if model.lost_in_a_row > LOST_AT_MOST {
                model.lost_in_a_row = 0;
                return Err(Halted::FellOver(error.to_string()));
            }
            tracing::warn!(model = model.needed.id, %error, "the model fell over a question and is started again");
            return Ok(None);
        }
    }
}

impl Attended {
    /// What it answers, opened first if it is not.
    async fn answer(
        &mut self,
        tool: &Tool,
        threads: usize,
        question: &Question,
    ) -> std::result::Result<Vec<u8>, melyxar_llama::Error> {
        let open = match &mut self.open {
            Some(open) => open,
            None => {
                let holds = self.needed.holds / MEBIBYTE;
                let held = match self.trusts_cards {
                    true => room_on_cards::take(tool.cards().await, holds, holds * self.needed.worth / 100),
                    false => None,
                };
                self.on_a_card = held.is_some();
                let card = held.as_ref().map(|held| &held.card);
                tracing::info!(
                    model = self.needed.id,
                    on = card.map_or("the processor", |card| card.name.as_str()),
                    "a model is being opened"
                );
                let options = Options {
                    model: &self.needed.model,
                    hearing: self.needed.hearing.as_deref(),
                    work: self.needed.work,
                    threads,
                    card,
                };
                let engine = Engine::open(tool, options).await?;
                self.open.insert(Open { engine, _held: held })
            }
        };
        Ok(open.engine.ask(question).await?.to_vec())
    }
}
