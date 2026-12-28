//! What the cards of this machine do about the grain of films, proved once
//! somebody wants it gone.
//!
//! The rest of what a card does is proved before the server answers anything.
//! This takes seconds a card, most of them spent timing it, for a wish most
//! servers never hear: so it waits for the wish. An account that has it has the
//! card proved ahead, as the server starts and as the choice is made; a film
//! opened before that is over waits for it.

use std::collections::BTreeMap;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use melyxar_ffmpeg::{Card, GrainSearch};

use crate::AppState;

/// How often it is asked, while a card is timed, whether it still has nothing
/// else to do.
const WATCHED_EVERY: Duration = Duration::from_millis(250);

/// What each card was found to do, by what it is chosen by.
#[derive(Default)]
pub struct GrainProofs {
    known: Mutex<BTreeMap<String, Found>>,
    /// Held while a card is asked: what is timed is how fast it goes left to
    /// itself, so one at a time.
    asking: tokio::sync::Mutex<()>,
}

struct Found {
    search: GrainSearch,
    /// Whether the cards had other work meanwhile, which makes the pace seen
    /// that of a card shared: looked at again once they have none.
    among_other_work: bool,
}

impl GrainProofs {
    fn all(&self) -> std::sync::MutexGuard<'_, BTreeMap<String, Found>> {
        self.known.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The card, with what it does about grain.
///
/// Waited for the first time only. Whatever was found then is answered from
/// there on, even seen among other work: a viewer is in front of the film,
/// and the card is asked again on the side (see [`look_again`]).
pub(crate) async fn proved(state: &AppState, card: Card) -> Card {
    if state.tools().is_none() || state.capabilities().is_none() {
        return card;
    }
    if known(state, &card.key).is_none() {
        // Apart from whoever asked: a viewer who changes their mind takes
        // their request back, and the next one would wait from the start.
        let (state, card) = (state.clone(), card.clone());
        let asked = tokio::spawn(async move {
            let _asking = state.grain_proofs().asking.lock().await;
            // Whoever asked meanwhile may have had the answer.
            if known(&state, &card.key).is_none() {
                ask(&state, &card).await;
            }
        });
        if let Err(error) = asked.await {
            tracing::warn!(%error, "a card could not be asked what it does about the grain of films");
        }
    }
    let removal = known(state, &card.key).and_then(|search| search.removal);
    Card { grain: removal, ..card }
}

/// Asks the card, and keeps what it answers over what was known of it.
async fn ask(state: &AppState, card: &Card) {
    let (Some(tools), Some(capabilities)) = (state.tools(), state.capabilities()) else {
        return;
    };
    let mut among_other_work = have_other_work(state).await;
    let mut asking = std::pin::pin!(GrainSearch::run(tools, card, &capabilities.encoders));
    let search = loop {
        tokio::select! {
            search = &mut asking => break search,
            () = tokio::time::sleep(WATCHED_EVERY) => {
                among_other_work = among_other_work || have_other_work(state).await;
            }
        }
    };
    among_other_work = among_other_work || have_other_work(state).await;
    crate::startup::report_the_trials(&search.trials);
    tracing::info!(
        card = card.name,
        how = ?search.removal,
        among_other_work,
        "a card was asked what it does about the grain of films"
    );
    state
        .grain_proofs()
        .all()
        .insert(card.key.clone(), Found { search, among_other_work });
}

/// Whether the cards work at something else right now. A film whose picture is
/// sent as it is asks nothing of them, even with its sound rebuilt.
async fn have_other_work(state: &AppState) -> bool {
    let rebuilding = match state.sessions() {
        Some(sessions) => sessions.pictures_rebuilt().await > 0,
        None => false,
    };
    rebuilding || crate::room_on_cards::holds_a_model()
}

/// Asks again, on the side and once nothing else works on them, the cards that
/// were seen sharing their time: the next film finds the answer waiting, and
/// one opened meanwhile goes by what was known before.
pub(crate) async fn look_again(state: &AppState) {
    let shared: Vec<String> = state
        .grain_proofs()
        .all()
        .iter()
        .filter(|(_, found)| found.among_other_work)
        .map(|(key, _)| key.clone())
        .collect();
    if shared.is_empty()
        || state.grain_proofs().asking.try_lock().is_err()
        || have_other_work(state).await
    {
        return;
    }
    let state = state.clone();
    tokio::spawn(async move {
        let _asking = state.grain_proofs().asking.lock().await;
        for card in cards_of(&state) {
            if shared.contains(&card.key) {
                ask(&state, &card).await;
            }
        }
    });
}

fn cards_of(state: &AppState) -> Vec<Card> {
    state
        .capabilities()
        .map(|capabilities| capabilities.cards().to_vec())
        .unwrap_or_default()
}

/// Proves the card that converts films ahead, on the side, when an account
/// wants the grain gone.
pub fn prove_ahead(state: &AppState) {
    let state = state.clone();
    tokio::spawn(async move {
        match state.database().somebody_wants_the_grain_gone().await {
            Ok(true) => {}
            Ok(false) => return,
            Err(error) => {
                tracing::warn!(%error, "whether anybody wants the grain gone could not be read");
                return;
            }
        }
        if let Ok(Some(card)) = crate::cards::in_use(&state).await {
            proved(&state, card).await;
        }
    });
}

/// Proves every card of the machine, for a report asked for by hand.
pub async fn prove_every_card(state: &AppState) {
    for card in cards_of(state) {
        proved(state, card).await;
    }
}

/// What was found of one card, when it was asked already.
pub(crate) fn known(state: &AppState, card: &str) -> Option<GrainSearch> {
    state.grain_proofs().all().get(card).map(|found| found.search.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A card that is on no machine, so that every trial of it is refused at
    /// once.
    fn a_card_nowhere() -> Card {
        Card {
            way: melyxar_ffmpeg::CardPath::Vaapi,
            key: "nowhere".to_string(),
            name: "nowhere".to_string(),
            device: "/dev/dri/renderD999".into(),
            address: "/dev/dri/renderD999".to_string(),
            encoders: [("h264".to_string(), "h264_vaapi".to_string())].into(),
            decoders: Default::default(),
            can_scale: true,
            tone_mapping: None,
            picture_subtitle_layout: None,
            ten_bit_encoders: Default::default(),
            grain: None,
        }
    }

    async fn carrying(card: Card) -> (tempfile::TempDir, AppState) {
        let (directory, state) = crate::an_empty_server().await;
        let capabilities = melyxar_ffmpeg::Capabilities {
            version: "ffmpeg version invented".to_string(),
            encoders: Default::default(),
            decoders: Default::default(),
            filters: Default::default(),
            hardware: Default::default(),
            card_search: melyxar_ffmpeg::CardSearch {
                cards: vec![card],
                ..Default::default()
            },
        };
        let state = AppState::new(
            state.config().clone(),
            state.database().clone(),
            Some(melyxar_ffmpeg::testing::tools()),
            Some(capabilities),
        );
        (directory, state)
    }

    #[tokio::test]
    async fn a_card_that_does_not_says_why() {
        let (_directory, state) = carrying(a_card_nowhere()).await;
        assert!(known(&state, "nowhere").is_none(), "nobody asked yet");

        let card = proved(&state, a_card_nowhere()).await;
        assert_eq!(card.grain, None);
        let said = known(&state, "nowhere").expect("asked");
        assert!(!said.trials.is_empty(), "why it does not is there to be read");
        assert!(said.trials.iter().all(|trial| !trial.worked && !trial.said.is_empty()));
    }

    #[tokio::test]
    async fn a_card_seen_among_other_work_is_asked_again_on_the_side_and_never_by_a_film() {
        let (_directory, state) = carrying(a_card_nowhere()).await;
        let shared = GrainSearch {
            removal: None,
            trials: Vec::new(),
        };
        for among_other_work in [false, true] {
            let found = Found { search: shared.clone(), among_other_work };
            state.grain_proofs().all().insert("nowhere".to_string(), found);
            proved(&state, a_card_nowhere()).await;
            assert_eq!(known(&state, "nowhere"), Some(shared.clone()), "nobody waits twice");
        }

        look_again(&state).await;
        let asked_again = async {
            while known(&state, "nowhere") == Some(shared.clone()) {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        };
        tokio::time::timeout(Duration::from_secs(20), asked_again)
            .await
            .expect("asked again on the side");
    }

    #[tokio::test]
    async fn a_card_asked_for_a_viewer_who_changed_their_mind_answers_all_the_same() {
        let (_directory, state) = carrying(a_card_nowhere()).await;
        let taken_back = tokio::time::timeout(Duration::ZERO, proved(&state, a_card_nowhere())).await;
        assert!(taken_back.is_err(), "the request is gone before the answer");

        let answered = async {
            while known(&state, "nowhere").is_none() {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        };
        tokio::time::timeout(Duration::from_secs(20), answered)
            .await
            .expect("the answer is kept for the next one");
    }

    #[tokio::test]
    async fn a_film_opened_while_a_card_is_asked_again_does_not_wait_for_it() {
        let (_directory, state) = carrying(a_card_nowhere()).await;
        let found = Found {
            search: GrainSearch { removal: None, trials: Vec::new() },
            among_other_work: true,
        };
        state.grain_proofs().all().insert("nowhere".to_string(), found);
        let _asked_again = state.grain_proofs().asking.lock().await;

        tokio::time::timeout(Duration::from_secs(1), proved(&state, a_card_nowhere()))
            .await
            .expect("answered from what is known");
    }

    #[tokio::test]
    async fn a_server_without_its_tools_says_nothing_of_grain() {
        let (_directory, state) = crate::an_empty_server().await;
        assert_eq!(proved(&state, a_card_nowhere()).await, a_card_nowhere());
        assert!(known(&state, "nowhere").is_none());
    }
}
