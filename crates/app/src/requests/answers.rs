//! What the provider answered lately, kept in memory for the pages of
//! requests: opening the showcase asks it a hundred questions, whose answers
//! are the same for everybody and move once a day at most. Without this, a
//! few accounts opening it would have the provider hold the whole server
//! back, the identification of films included.

use std::collections::HashMap;
use std::future::Future;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use melyxar_metadata::provider::Result;
use melyxar_metadata::{
    Candidate, Catalogue, Details, Genre, Listing, MetadataProvider, PersonDetails, Release, SeasonDetails, Whose,
};
use tokio::sync::Semaphore;

const HALF_A_DAY: Duration = Duration::from_secs(12 * 3600);
const A_DAY: Duration = Duration::from_secs(24 * 3600);

/// How many questions about where a title is out are put at once, for the
/// whole server: they come by the page, one for each title on it.
const RELEASES_AT_ONCE: usize = 4;

/// Answers of one kind, each under its question.
struct Kept<T> {
    answers: Mutex<HashMap<String, (Instant, Arc<T>)>>,
    lasts: Duration,
    /// How many are held at the most; the oldest gives way.
    room: usize,
}

impl<T> Kept<T> {
    fn new(lasts: Duration, room: usize) -> Self {
        Self {
            answers: Mutex::default(),
            lasts,
            room,
        }
    }

    fn known(&self, question: &str, at: Instant) -> Option<Arc<T>> {
        let answers = self.answers.lock().unwrap_or_else(PoisonError::into_inner);
        let (since, answer) = answers.get(question)?;
        (at.duration_since(*since) < self.lasts).then(|| answer.clone())
    }

    fn keep(&self, question: String, answer: T, at: Instant) -> Arc<T> {
        let answer = Arc::new(answer);
        let mut answers = self.answers.lock().unwrap_or_else(PoisonError::into_inner);
        answers.insert(question, (at, answer.clone()));
        if answers.len() > self.room {
            answers.retain(|_, (since, _)| at.duration_since(*since) < self.lasts);
        }
        while answers.len() > self.room {
            let Some(oldest) = answers.iter().min_by_key(|(_, (since, _))| *since).map(|(name, _)| name.clone())
            else {
                break;
            };
            answers.remove(&oldest);
        }
        answer
    }

    /// The answer kept, or the one the provider gives now. A refusal is not
    /// kept: the next page asks again.
    async fn or_ask(&self, question: String, ask: impl Future<Output = Result<T>>) -> Result<Arc<T>> {
        if let Some(known) = self.known(&question, Instant::now()) {
            return Ok(known);
        }
        let answer = ask.await?;
        Ok(self.keep(question, answer, Instant::now()))
    }
}

/// Every answer kept, one for the whole server.
pub struct Answers {
    genres: Kept<Vec<Genre>>,
    lists: Kept<Vec<Candidate>>,
    details: Kept<Details>,
    seasons: Kept<SeasonDetails>,
    people: Kept<PersonDetails>,
    releases: Kept<Release>,
    turns: Semaphore,
}

impl Default for Answers {
    fn default() -> Self {
        Self {
            genres: Kept::new(A_DAY, 20),
            lists: Kept::new(HALF_A_DAY, 500),
            details: Kept::new(A_DAY, 200),
            seasons: Kept::new(A_DAY, 200),
            people: Kept::new(A_DAY, 100),
            releases: Kept::new(A_DAY, 5000),
            turns: Semaphore::new(RELEASES_AT_ONCE),
        }
    }
}

impl Answers {
    pub async fn genres<P: MetadataProvider>(
        &self,
        provider: &P,
        catalogue: Catalogue,
        language: &str,
    ) -> Result<Arc<Vec<Genre>>> {
        self.genres
            .or_ask(format!("{catalogue:?} {language}"), provider.genres(catalogue, language))
            .await
    }

    pub async fn listed<P: MetadataProvider>(
        &self,
        provider: &P,
        what: Listing<'_>,
        page: u32,
        language: &str,
    ) -> Result<Arc<Vec<Candidate>>> {
        self.lists
            .or_ask(format!("{what:?} {page} {language}"), provider.listed(what, page, language))
            .await
    }

    pub async fn works_of<P: MetadataProvider>(
        &self,
        provider: &P,
        whose: Whose<'_>,
        language: &str,
    ) -> Result<Arc<Vec<Candidate>>> {
        self.lists
            .or_ask(format!("{whose:?} {language}"), provider.works_of(whose, 1, language))
            .await
    }

    /// A title described, its trailers in the order to offer them.
    pub async fn details<P: MetadataProvider>(
        &self,
        provider: &P,
        catalogue: Catalogue,
        id: &str,
        language: &str,
    ) -> Result<Arc<Details>> {
        self.details
            .or_ask(format!("{catalogue:?} {id} {language}"), async {
                let mut details = provider.details(catalogue, id, language).await?;
                melyxar_metadata::best_first(&mut details.trailers, language);
                Ok(details)
            })
            .await
    }

    pub async fn season<P: MetadataProvider>(
        &self,
        provider: &P,
        series: &str,
        number: i32,
        language: &str,
    ) -> Result<Arc<SeasonDetails>> {
        self.seasons
            .or_ask(format!("{series} {number} {language}"), provider.season(series, number, language))
            .await
    }

    pub async fn person<P: MetadataProvider>(
        &self,
        provider: &P,
        id: &str,
        language: &str,
    ) -> Result<Arc<PersonDetails>> {
        self.people
            .or_ask(format!("{id} {language}"), provider.person(id, language))
            .await
    }

    pub async fn release<P: MetadataProvider>(
        &self,
        provider: &P,
        catalogue: Catalogue,
        id: &str,
        language: &str,
    ) -> Result<Arc<Release>> {
        self.releases
            .or_ask(format!("{catalogue:?} {id} {language}"), async {
                // Never closed, so there is always a turn to wait for.
                let _turn = self.turns.acquire().await;
                provider.release(catalogue, id, language).await
            })
            .await
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use melyxar_metadata::ProviderError;

    use super::*;

    #[tokio::test]
    async fn a_question_is_put_once_and_a_refusal_is_put_again() {
        let kept: Kept<u32> = Kept::new(A_DAY, 10);
        let asked = AtomicUsize::new(0);
        let ask = |answer: Result<u32>| {
            let asked = &asked;
            async move {
                asked.fetch_add(1, Ordering::Relaxed);
                answer
            }
        };
        assert!(kept.or_ask("one".into(), ask(Err(ProviderError::Unauthorised))).await.is_err());
        assert_eq!(*kept.or_ask("one".into(), ask(Ok(1))).await.expect("answered"), 1);
        assert_eq!(*kept.or_ask("one".into(), ask(Ok(2))).await.expect("kept"), 1);
        assert_eq!(asked.load(Ordering::Relaxed), 2);
    }

    #[test]
    fn an_answer_too_old_is_forgotten_and_the_oldest_gives_way() {
        let kept: Kept<u32> = Kept::new(Duration::from_secs(60), 2);
        let start = Instant::now();
        let after = |seconds| start + Duration::from_secs(seconds);
        kept.keep("one".into(), 1, start);
        assert!(kept.known("one", after(59)).is_some());
        assert!(kept.known("one", after(60)).is_none());

        kept.keep("two".into(), 2, after(10));
        kept.keep("three".into(), 3, after(20));
        assert!(kept.known("one", after(21)).is_none(), "the oldest gave way");
        assert_eq!(kept.known("two", after(21)).as_deref(), Some(&2));
        assert_eq!(kept.known("three", after(21)).as_deref(), Some(&3));
    }
}
