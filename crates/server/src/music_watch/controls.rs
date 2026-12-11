//! The presses on the player of music, under the `music-controls` tag.

use serde::Deserialize;

use super::Said;

/// What was pressed, as the player names its commands.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum Command {
    Play,
    Toggle,
    Pause,
    Resume,
    Stop,
    Next,
    Previous,
    Seek,
    SetVolume,
    SetMuted,
    ToggleShuffle,
    CycleRepeat,
    Jump,
    PlayNext,
    PlayLast,
    Remove,
    Move,
}

impl Command {
    pub(super) fn as_word(self) -> &'static str {
        match self {
            Self::Play => "play these songs",
            Self::Toggle => "play or pause",
            Self::Pause => "pause",
            Self::Resume => "resume",
            Self::Stop => "stop",
            Self::Next => "next",
            Self::Previous => "previous",
            Self::Seek => "move in the song",
            Self::SetVolume => "volume",
            Self::SetMuted => "mute",
            Self::ToggleShuffle => "shuffle",
            Self::CycleRepeat => "repeat",
            Self::Jump => "a song of the queue",
            Self::PlayNext => "play next",
            Self::PlayLast => "play last",
            Self::Remove => "take out of the queue",
            Self::Move => "move in the queue",
        }
    }
}

#[derive(Debug, Deserialize)]
pub(super) struct Pressed {
    command: Command,
    /// Whether this tab holds the sound, or sends the press to the one that
    /// does.
    holds: bool,
    /// What the press carried when it is a number: a second, a volume, a
    /// place in the queue.
    #[serde(default)]
    value: Option<f64>,
}

pub(super) fn write(by: &Said, seen: &Pressed) {
    tracing::debug!(
        account = by.account,
        song = by.song.as_ref().map(tracing::field::display),
        holds = seen.holds,
        value = seen.value,
        "pressed: {}",
        seen.command.as_word()
    );
}

/// What another device of the account asked, as the order names it.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Asked {
    Toggle,
    Pause,
    Resume,
    Stop,
    Seek,
    Step,
    Next,
    Previous,
    Volume,
    Muted,
    Audio,
    Subtitle,
    Shuffle,
    Repeat,
    Jump,
    PlayWork,
    PlaySongs,
}

impl Asked {
    fn as_word(self) -> &'static str {
        match self {
            Self::Toggle => "toggle",
            Self::Pause => "pause",
            Self::Resume => "resume",
            Self::Stop => "stop",
            Self::Seek => "seek",
            Self::Step => "step",
            Self::Next => "next",
            Self::Previous => "previous",
            Self::Volume => "volume",
            Self::Muted => "muted",
            Self::Audio => "audio",
            Self::Subtitle => "subtitle",
            Self::Shuffle => "shuffle",
            Self::Repeat => "repeat",
            Self::Jump => "jump",
            Self::PlayWork => "play a work",
            Self::PlaySongs => "play songs",
        }
    }
}

/// An order from another device, at the moment this page heard it.
///
/// The other end of what the server writes when it hands the order down the
/// line: the gap between the two is how long the order spent on the way, and
/// whether the page was allowed to answer it, shown or hidden, is what tells
/// a slow line from a page that did nothing.
#[derive(Debug, Deserialize)]
pub(super) struct Ordered {
    order: Asked,
    /// Whether this page answers to the music: false for an order it left
    /// alone.
    answers: bool,
    /// Whether the page was shown, rather than hidden, when it heard.
    visible: bool,
    /// Whether this page is the application's.
    app: bool,
    /// Whether this tab holds the sound.
    holds: bool,
}

pub(super) fn write_order(by: &Said, seen: &Ordered) {
    tracing::debug!(
        account = by.account,
        song = by.song.as_ref().map(tracing::field::display),
        answers = seen.answers,
        visible = seen.visible,
        app = seen.app,
        holds = seen.holds,
        "order heard: {}",
        seen.order.as_word()
    );
}
