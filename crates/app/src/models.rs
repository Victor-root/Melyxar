//! The models on the disk: the ones that listen and the ones that translate.
//!
//! Both are chosen the same way by the administrator, among the few the server
//! offers: downloaded as a job like any other, so the page shows how far it
//! has got, then put to use, or taken off the disk. This is that, once; what
//! each is used for lives with what uses it.
//!
//! A model may be several files, some of which serve others as well: they are
//! fetched once, and stay for as long as one of the models needs them.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use melyxar_core::job::{JobKind, JobPriority, JobStep};
use melyxar_jobs::{JobHandle, StartedJob};
use melyxar_metadata::model_files::{self, DownloadError, Model, ModelFile};
use melyxar_metadata::{speech_models, translation_models};

use crate::{AppError, AppState, Result};

/// A mebibyte, the unit a download is counted in so its numbers stay small.
const MEBIBYTE: u64 = 1024 * 1024;

/// How often the progress of a download is passed on.
const EVERY: Duration = Duration::from_secs(1);

/// Held by whichever download is under way. Two models may need the same file:
/// fetched one after the other, the second finds what the first brought.
static ONE_AT_A_TIME: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// What the page shows of one model.
#[derive(Debug, Clone)]
pub struct ModelStatus {
    pub id: &'static str,
    /// What its files weigh.
    pub bytes: u64,
    /// Whether every one of them is whole on the disk.
    pub downloaded: bool,
    /// Whether a download of it is under way.
    pub downloading: bool,
}

/// What an administrator can be told to put right.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refused {
    /// A model the server does not offer.
    UnknownModel,
    /// A model chosen before it was downloaded.
    NotDownloaded,
    /// An effort the server does not know.
    UnknownEffort,
    /// A language subtitles are not translated into.
    UnknownLanguage,
}

impl Refused {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::UnknownModel => "unknown_model",
            Self::NotDownloaded => "not_downloaded",
            Self::UnknownEffort => "unknown_effort",
            Self::UnknownLanguage => "unknown_language",
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum Trouble {
    #[error("refused")]
    Refused(Refused),
    #[error(transparent)]
    Failed(#[from] AppError),
}

impl From<melyxar_database::DatabaseError> for Trouble {
    fn from(error: melyxar_database::DatabaseError) -> Self {
        Self::Failed(error.into())
    }
}

/// What a model is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    /// Writing down what is said in a video.
    Listening,
    /// Putting what was written into another language.
    Translating,
}

/// The models that serve one purpose, and which of them is in use.
#[derive(Clone)]
pub(crate) struct Shelf {
    state: AppState,
    purpose: Purpose,
}

impl Shelf {
    pub(crate) fn of(state: &AppState, purpose: Purpose) -> Self {
        Self { state: state.clone(), purpose }
    }

    fn models(&self) -> &'static [Model] {
        match self.purpose {
            Purpose::Listening => &speech_models::MODELS,
            Purpose::Translating => &translation_models::MODELS,
        }
    }

    fn folder(&self) -> PathBuf {
        let directories = &self.state.config().directories;
        match self.purpose {
            Purpose::Listening => directories.speech_models(),
            Purpose::Translating => directories.translation_models(),
        }
    }

    fn job(&self) -> (JobKind, JobStep) {
        match self.purpose {
            Purpose::Listening => (JobKind::DownloadSpeechModel, JobStep::DownloadingSpeechModel),
            Purpose::Translating => (JobKind::DownloadTranslationModel, JobStep::DownloadingTranslationModel),
        }
    }

    pub(crate) fn path_of(&self, file: &ModelFile) -> PathBuf {
        self.folder().join(file.name)
    }

    fn is_here(&self, file: &ModelFile) -> bool {
        model_files::is_whole(file, &self.path_of(file))
    }

    fn is_whole(&self, model: &Model) -> bool {
        model.files.iter().all(|file| self.is_here(file))
    }

    /// The model called by this word, refused when the server offers none.
    pub(crate) fn offered(&self, id: &str) -> std::result::Result<&'static Model, Trouble> {
        self.models().iter().find(|model| model.id == id).ok_or(Trouble::Refused(Refused::UnknownModel))
    }

    async fn kept(&self) -> Result<Option<String>> {
        let database = self.state.database();
        Ok(match self.purpose {
            Purpose::Listening => database.speech_model().await?,
            Purpose::Translating => database.translation().await?.model,
        })
    }

    async fn keep(&self, model: Option<&str>) -> Result<()> {
        let database = self.state.database();
        match self.purpose {
            Purpose::Listening => database.set_speech_model(model).await?,
            Purpose::Translating => database.set_translation_model(model).await?,
        }
        Ok(())
    }

    /// The model in use, once one has been chosen and is whole on the disk.
    pub(crate) async fn in_use(&self) -> Result<Option<&'static Model>> {
        let kept = self.kept().await?;
        Ok(kept.and_then(|id| self.offered(&id).ok()).filter(|model| self.is_whole(model)))
    }

    /// Chooses the model in use, or none. One that is not on the disk cannot
    /// be: videos would wait for something that never comes.
    async fn choose(&self, id: Option<&str>) -> std::result::Result<(), Trouble> {
        let model = id.map(|id| self.offered(id)).transpose()?;
        if model.is_some_and(|model| !self.is_whole(model)) {
            return Err(Trouble::Refused(Refused::NotDownloaded));
        }
        Ok(self.keep(model.map(|model| model.id)).await?)
    }

    /// What each of them is at.
    pub(crate) async fn status(&self) -> Result<Vec<ModelStatus>> {
        let (kind, _) = self.job();
        let mut found = Vec::with_capacity(self.models().len());
        for model in self.models() {
            found.push(ModelStatus {
                id: model.id,
                bytes: model.bytes(),
                downloaded: self.is_whole(model),
                downloading: self.state.database().has_unfinished_job(kind, Some(model.id)).await?,
            });
        }
        Ok(found)
    }

    /// Downloads a model. When none is in use, it is once it is there: that is
    /// what it was asked for.
    async fn download_it(&self, model: &'static Model, handle: &JobHandle) -> Result<()> {
        if !self.is_whole(model) {
            self.fetch(model, handle).await?;
        }
        if self.is_whole(model) && self.in_use().await?.is_none() {
            self.keep(Some(model.id)).await?;
        }
        Ok(())
    }

    async fn fetch(&self, model: &'static Model, handle: &JobHandle) -> Result<()> {
        tokio::fs::create_dir_all(self.folder()).await?;
        let mut stopped = handle.cancelled_when();
        let _alone = tokio::select! {
            alone = ONE_AT_A_TIME.lock() => alone,
            _ = stopped.wait_for(|stopped| *stopped) => return Ok(()),
        };
        let missing: Vec<&ModelFile> = model.files.iter().filter(|file| !self.is_here(file)).collect();
        let (_, step) = self.job();
        handle.at_step(step).await;
        handle.set_total((missing.iter().map(|file| file.bytes).sum::<u64>() / MEBIBYTE) as i64 + 1).await;

        let mut before = 0;
        let mut reported = 0;
        for file in missing {
            handle.now_working_on(Some(file.name)).await;
            match self.fetch_a_file(file, before, &mut reported, handle).await {
                Ok(()) => before += file.bytes,
                // A stop somebody asked for is not a fault, and the job says so
                // on its own when it ends.
                Err(DownloadError::Stopped) => return Ok(()),
                Err(error) => {
                    tracing::warn!(model = model.id, file = file.name, %error, "a model could not be downloaded");
                    return Err(AppError::Domain(melyxar_core::Error::internal(error.to_string())));
                }
            }
        }
        tracing::info!(model = model.id, "a model was downloaded");
        Ok(())
    }

    /// Fetches one of the files, after `before` bytes of the others, telling
    /// the job each mebibyte that arrives.
    async fn fetch_a_file(
        &self,
        file: &ModelFile,
        before: u64,
        reported: &mut u64,
        handle: &JobHandle,
    ) -> std::result::Result<(), DownloadError> {
        // The download reports into a number the job reads once a second: its
        // callback is not async, and a write to the database for every chunk
        // would be a write for every few kilobytes.
        let seen = Arc::new(AtomicU64::new(0));
        let reporting = seen.clone();
        let stopped = handle.clone();
        let to = self.path_of(file);
        let mut downloading = std::pin::pin!(model_files::download(
            file,
            &to,
            move |done| reporting.store(done, Ordering::Relaxed),
            move || stopped.is_cancelled(),
        ));
        let mut tick = tokio::time::interval(EVERY);
        loop {
            tokio::select! {
                outcome = &mut downloading => return outcome,
                _ = tick.tick() => {
                    let now = (before + seen.load(Ordering::Relaxed)) / MEBIBYTE;
                    if now > *reported {
                        handle.advance((now - *reported) as i64).await;
                        *reported = now;
                    }
                }
            }
        }
    }

    /// The files of a model no other one that is here needs.
    fn of_no_use_without(&self, model: &'static Model) -> impl Iterator<Item = &'static ModelFile> {
        let others: Vec<&ModelFile> = self
            .models()
            .iter()
            .filter(|other| other.id != model.id && self.is_whole(other))
            .flat_map(|other| other.files)
            .collect();
        model.files.iter().filter(move |file| !others.contains(file))
    }
}

/// Chooses the model used for something, or none.
pub async fn choose(state: &AppState, purpose: Purpose, id: Option<&str>) -> std::result::Result<(), Trouble> {
    Shelf::of(state, purpose).choose(id).await
}

/// Takes a model off the disk. If it was the one in use, none is, and what it
/// wrote stays.
pub async fn forget(state: &AppState, purpose: Purpose, id: &str) -> std::result::Result<(), Trouble> {
    let shelf = Shelf::of(state, purpose);
    let model = shelf.offered(id)?;
    if shelf.kept().await?.as_deref() == Some(model.id) {
        shelf.keep(None).await?;
    }
    for file in shelf.of_no_use_without(model) {
        match tokio::fs::remove_file(shelf.path_of(file)).await {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(Trouble::Failed(AppError::Directory(error))),
        }
    }
    Ok(())
}

/// Starts downloading a model, as a job the page can follow and stop.
pub async fn download(state: &AppState, purpose: Purpose, id: &str) -> std::result::Result<StartedJob, Trouble> {
    let shelf = Shelf::of(state, purpose);
    let model = shelf.offered(id)?;
    let (kind, _) = shelf.job();
    let started = state
        .jobs()
        .clone()
        .start(kind, JobPriority::REQUESTED, Some(model.id.to_string()), move |handle| async move {
            shelf.download_it(model, &handle).await.map_err(|error| error.to_string())
        })
        .await
        .map_err(AppError::from)?;
    Ok(started)
}

/// Takes off the disk the models an earlier version of the server downloaded
/// and this one has no use for: gigabytes nobody would think of looking for.
///
/// Both folders are the server's own and hold nothing else.
pub async fn forget_what_is_no_longer_offered(state: &AppState) {
    for purpose in [Purpose::Listening, Purpose::Translating] {
        let shelf = Shelf::of(state, purpose);
        let Ok(mut entries) = tokio::fs::read_dir(shelf.folder()).await else {
            continue;
        };
        while let Ok(Some(entry)) = entries.next_entry().await {
            let name = entry.file_name().to_string_lossy().into_owned();
            if shelf.models().iter().flat_map(|model| model.files).any(|file| file.name == name) {
                continue;
            }
            let path = entry.path();
            let removed = match entry.file_type().await {
                Ok(kind) if kind.is_dir() => tokio::fs::remove_dir_all(&path).await,
                _ => tokio::fs::remove_file(&path).await,
            };
            match removed {
                Ok(()) => tracing::info!(name, "a model no longer in use was taken off the disk"),
                Err(error) => tracing::warn!(name, %error, "a model no longer in use could not be taken off the disk"),
            }
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::speech::tests::a_server;

    /// A model that is on the disk: sparse files of exactly the right size.
    pub(crate) fn put_on_the_disk(shelf: &Shelf, id: &str) {
        for file in shelf.offered(id).expect("a model that is offered").files {
            let written = std::fs::File::create(shelf.path_of(file)).expect("created");
            written.set_len(file.bytes).expect("a sparse file");
        }
    }

    /// One model of each purpose, by its word.
    const ONE_OF_EACH: [(Purpose, &str); 2] = [(Purpose::Listening, "cohere_2"), (Purpose::Translating, "hy_mt3_7b")];

    #[tokio::test]
    async fn a_model_can_be_used_only_once_it_is_whole_on_the_disk_and_forgotten_is_used_no_more() {
        let (_directory, state) = a_server().await;
        for (purpose, id) in ONE_OF_EACH {
            let shelf = Shelf::of(&state, purpose);
            assert!(matches!(choose(&state, purpose, Some("everything")).await, Err(Trouble::Refused(Refused::UnknownModel))));
            assert!(matches!(choose(&state, purpose, Some(id)).await, Err(Trouble::Refused(Refused::NotDownloaded))));
            let model = shelf.offered(id).expect("offered");
            put_on_the_disk(&shelf, id);
            let last = shelf.path_of(model.files.last().expect("a file"));
            std::fs::write(&last, b"cut short").expect("written");
            assert!(
                matches!(choose(&state, purpose, Some(id)).await, Err(Trouble::Refused(Refused::NotDownloaded))),
                "a cut file is not a model"
            );

            put_on_the_disk(&shelf, id);
            choose(&state, purpose, Some(id)).await.expect("chosen");
            assert_eq!(shelf.in_use().await.expect("read").map(|model| model.id), Some(id));
            let shown = shelf.status().await.expect("read");
            assert!(shown.iter().all(|model| model.downloaded == (model.id == id) && !model.downloading));
            choose(&state, purpose, None).await.expect("none");
            assert_eq!(shelf.in_use().await.expect("read"), None);

            choose(&state, purpose, Some(id)).await.expect("chosen");
            forget(&state, purpose, id).await.expect("forgotten");
            assert!(!last.exists());
            assert_eq!(shelf.in_use().await.expect("read"), None, "what is gone is not in use");
            forget(&state, purpose, id).await.expect("forgetting what is not there is no fault");
            assert!(matches!(forget(&state, purpose, "everything").await, Err(Trouble::Refused(Refused::UnknownModel))));
        }
    }

    #[tokio::test]
    async fn a_model_asked_for_while_none_is_in_use_is_put_to_use_and_one_more_changes_nothing() {
        let (_directory, state) = a_server().await;
        let shelf = Shelf::of(&state, Purpose::Translating);
        for id in ["hy_mt3_7b", "hy_mt3_1_8b"] {
            // Already whole, so nothing is fetched: what follows a download is
            // what is looked at.
            put_on_the_disk(&shelf, id);
            download(&state, Purpose::Translating, id).await.expect("started").completion.await.expect("ended");
            assert_eq!(shelf.in_use().await.expect("read").map(|model| model.id), Some("hy_mt3_7b"));
        }
    }

    #[tokio::test]
    async fn a_file_two_models_share_stays_until_the_last_of_them_goes() {
        let (_directory, state) = a_server().await;
        let shelf = Shelf::of(&state, Purpose::Listening);
        let names = || {
            let mut found: Vec<_> = std::fs::read_dir(shelf.folder()).expect("read").flatten().map(|entry| entry.file_name()).collect();
            found.sort();
            found
        };
        put_on_the_disk(&shelf, "cohere_2");
        put_on_the_disk(&shelf, "cohere_2_nano");
        assert_eq!(names().len(), 6, "two files each, and two for both");

        forget(&state, Purpose::Listening, "cohere_2").await.expect("forgotten");
        let light = shelf.offered("cohere_2_nano").expect("offered");
        assert!(shelf.is_whole(light), "the one that is left still has all it needs");
        assert_eq!(names().len(), 4);
        forget(&state, Purpose::Listening, "cohere_2_nano").await.expect("forgotten");
        assert!(names().is_empty());
    }

    #[tokio::test]
    async fn what_an_earlier_version_downloaded_is_taken_off_the_disk_and_nothing_else() {
        let (_directory, state) = a_server().await;
        let shelf = Shelf::of(&state, Purpose::Translating);
        put_on_the_disk(&shelf, "hy_mt3_1_8b");
        std::fs::create_dir_all(shelf.folder().join("en-fr")).expect("folder");
        std::fs::write(shelf.folder().join("en-fr").join("model.bin"), b"old").expect("written");
        std::fs::write(shelf.folder().join("half.part"), b"half").expect("written");

        forget_what_is_no_longer_offered(&state).await;
        let left: Vec<_> = std::fs::read_dir(shelf.folder()).expect("read").flatten().map(|entry| entry.file_name()).collect();
        assert_eq!(left, ["Hy-MT3-1.8B-Q8_0.gguf"]);
    }
}
