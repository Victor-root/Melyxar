//! What the cards of this machine do about the grain of films, proved once
//! somebody wants it gone.
//!
//! The rest of what a card does is proved before the server answers anything.
//! This takes seconds a card, most of them spent timing it, for a wish most
//! servers never hear: so it waits for the wish. An account that has it has the
//! card proved ahead, as the server starts and as the choice is made; a film
//! opened before that is over waits for it.

use std::collections::BTreeMap;
use std::time::Duration;

use melyxar_ffmpeg::{Card, GrainSearch};
use tokio::sync::Mutex;

use crate::AppState;

/// How often it is asked, while a card is timed, whether it still has nothing
/// else to do.
const WATCHED_EVERY: Duration = Duration::from_millis(250);

/// What each card was found to do, by what it is chosen by.
#[derive(Default)]
pub struct GrainProofs(Mutex<BTreeMap<String, Found>>);

struct Found {
    search: GrainSearch,
    /// Whether the cards had other work meanwhile, which makes the pace seen
    /// that of a card shared: looked at again once they have none.
    among_other_work: bool,
}

/// The card, with what it does about grain.
///
/// One card at a time, since what is timed is how fast it goes left to itself:
/// whoever asks meanwhile waits for the answer.
pub(crate) async fn proved(state: &AppState, card: Card) -> Card {
    let (Some(tools), Some(capabilities)) = (state.tools(), state.capabilities()) else {
        return card;
    };
    let mut known = state.grain_proofs().0.lock().await;
    let mut among_other_work = have_other_work(state).await;
    let stands = known
        .get(&card.key)
        .is_some_and(|found| !found.among_other_work || among_other_work);
    if !stands {
        let mut asking = std::pin::pin!(GrainSearch::run(tools, &card, &capabilities.encoders));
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
        known.insert(card.key.clone(), Found { search, among_other_work });
    }
    let removal = known.get(&card.key).and_then(|found| found.search.removal.clone());
    Card { grain: removal, ..card }
}

/// Whether the cards work at something else right now.
async fn have_other_work(state: &AppState) -> bool {
    crate::giving_way::is_a_film_being_converted(state).await
        || crate::room_on_cards::holds_a_model()
}

/// Asks again, on the side and once nothing else works on them, the cards that
/// were seen sharing their time: the next film finds the answer waiting.
pub(crate) async fn look_again(state: &AppState) {
    let shared: Vec<String> = match state.grain_proofs().0.try_lock() {
        Ok(known) => known
            .iter()
            .filter(|(_, found)| found.among_other_work)
            .map(|(key, _)| key.clone())
            .collect(),
        Err(_) => return,
    };
    if shared.is_empty() || have_other_work(state).await {
        return;
    }
    let state = state.clone();
    tokio::spawn(async move {
        for card in cards_of(&state) {
            if shared.contains(&card.key) {
                proved(&state, card).await;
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

/// What was found of one card, when it was asked already. Nothing while a card
/// is being asked, rather than a wait.
pub(crate) fn known(state: &AppState, card: &str) -> Option<GrainSearch> {
    let known = state.grain_proofs().0.try_lock().ok()?;
    known.get(card).map(|found| found.search.clone())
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
    async fn a_card_is_asked_once_unless_it_was_seen_among_other_work() {
        let (_directory, state) = carrying(a_card_nowhere()).await;
        let shared = GrainSearch {
            removal: None,
            trials: Vec::new(),
        };
        let found = |among_other_work| Found {
            search: shared.clone(),
            among_other_work,
        };
        let keep = |found: Found| async {
            state.grain_proofs().0.lock().await.insert("nowhere".to_string(), found);
            proved(&state, a_card_nowhere()).await;
            known(&state, "nowhere").expect("asked")
        };
        assert_eq!(keep(found(false)).await, shared, "seen with the card to itself, it stands");
        assert_ne!(keep(found(true)).await, shared, "asked again");

        // Without waiting for the next film.
        state.grain_proofs().0.lock().await.insert("nowhere".to_string(), found(true));
        look_again(&state).await;
        let asked_again = async {
            while known(&state, "nowhere").is_none_or(|found| found == shared) {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        };
        tokio::time::timeout(Duration::from_secs(20), asked_again)
            .await
            .expect("asked again on the side");
    }

    #[tokio::test]
    async fn a_server_without_its_tools_says_nothing_of_grain() {
        let (_directory, state) = crate::an_empty_server().await;
        assert_eq!(proved(&state, a_card_nowhere()).await, a_card_nowhere());
        assert!(known(&state, "nowhere").is_none());
    }
}
