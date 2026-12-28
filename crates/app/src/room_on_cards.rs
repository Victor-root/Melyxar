//! How much room the graphics cards have left for the models.
//!
//! A card says how much of its memory is free, and some say the same thing
//! whatever is on them: a second model would be put on a card the first has
//! filled. So what the models hold is counted here as well, for all the jobs
//! that open some, and a card has the room the two agree on.

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};

use melyxar_llama::Card;

static ON_THE_CARDS: Mutex<Option<HashMap<String, OnACard>>> = Mutex::new(None);

/// One card, in mebibytes.
#[derive(Debug, Clone, Copy, Default)]
struct OnACard {
    /// What it said was free when no model was on it.
    room: u64,
    /// What the models on it hold.
    held: u64,
}

/// The room a model takes on a card, given back when this is let go of.
#[derive(Debug)]
pub(crate) struct Held {
    pub(crate) card: Card,
    mebibytes: u64,
}

impl Drop for Held {
    fn drop(&mut self) {
        on_the_cards(|cards| {
            if let Some(on_it) = cards.get_mut(&self.card.id) {
                on_it.held = on_it.held.saturating_sub(self.mebibytes);
            }
        });
    }
}

fn on_the_cards<T>(act: impl FnOnce(&mut HashMap<String, OnACard>) -> T) -> T {
    let mut cards = ON_THE_CARDS.lock().unwrap_or_else(PoisonError::into_inner);
    act(cards.get_or_insert_default())
}

/// Takes room on the card that has the most, for a model that holds `holds`
/// mebibytes and is worth having there from `at_least` of them. Nothing when
/// none of these cards has that much.
pub(crate) fn take(cards: Vec<Card>, holds: u64, at_least: u64) -> Option<Held> {
    on_the_cards(|known| {
        let mut free = |card: &Card| {
            let on_it = known.entry(card.id.clone()).or_default();
            if on_it.held == 0 {
                on_it.room = card.free_mebibytes;
            }
            card.free_mebibytes.min(on_it.room.saturating_sub(on_it.held))
        };
        let (free, card) = cards.into_iter().map(|card| (free(&card), card)).max_by_key(|(free, _)| *free)?;
        if free < at_least {
            return None;
        }
        let mebibytes = holds.min(free);
        known.entry(card.id.clone()).or_default().held += mebibytes;
        Some(Held { card, mebibytes })
    })
}

/// Whether a model is on any of the cards right now.
pub(crate) fn holds_a_model() -> bool {
    on_the_cards(|cards| cards.values().any(|on_it| on_it.held > 0))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A card of this test alone: what is counted is counted for everybody.
    fn card(id: &str, free_mebibytes: u64) -> Card {
        Card { id: id.to_string(), name: id.to_string(), free_mebibytes }
    }

    #[test]
    fn a_card_that_always_says_the_same_is_not_filled_twice() {
        let says = || vec![card("same", 5_479)];
        let first = take(says(), 2_561, 2_561).expect("there is room");
        assert!(take(says(), 3_125, 3_125).is_none(), "2918 are left");
        let second = take(says(), 2_875, 2_875).expect("there is just enough");
        assert!(take(says(), 100, 100).is_none());
        drop(first);
        assert!(take(says(), 2_561, 2_561).is_some(), "and what is let go of is there again");
        drop(second);
    }

    #[test]
    fn a_card_that_says_what_is_left_is_believed_once_and_not_twice() {
        let first = take(vec![card("honest", 8_160)], 2_561, 2_561).expect("there is room");
        // It says 5700 now, which is what the first left.
        let second = take(vec![card("honest", 5_700)], 5_000, 5_000).expect("there is room");
        assert!(take(vec![card("honest", 700)], 600, 600).is_none(), "599 are left by its count");
        drop((first, second));
        // Something else came on it since.
        assert!(take(vec![card("honest", 1_000)], 2_561, 2_561).is_none());
    }

    #[test]
    fn the_card_with_the_most_room_is_taken_and_part_of_a_model_may_do() {
        let cards = || vec![card("small", 2_000), card("large", 4_000)];
        let whole = take(cards(), 3_000, 3_000).expect("there is room");
        assert_eq!(whole.card.id, "large");
        let part = take(cards(), 3_000, 1_800).expect("part of it fits");
        assert_eq!((part.card.id.as_str(), part.mebibytes), ("small", 2_000));
        assert!(take(Vec::new(), 1, 1).is_none());
    }
}
