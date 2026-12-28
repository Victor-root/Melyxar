//! The videos somebody asked to have subtitled at once, and the passes over
//! whole libraries that stand aside for them.
//!
//! A pass can take days and holds its models open for as long, on a card that
//! seldom has the room for a second set of them. So one video asked for waits
//! for the pass to have let go of its models, the pass waits for the video to
//! be done, and several videos asked for are done one after the other, in the
//! order they were.

use std::sync::Arc;

use melyxar_core::id::MediaSourceId;
use tokio::sync::watch;

#[derive(Debug, Default)]
struct Line {
    /// The videos asked for, the one being done first.
    asked: Vec<MediaSourceId>,
    /// How many passes hold models open.
    passes: usize,
}

/// Shared by the whole server.
#[derive(Clone, Default)]
pub(crate) struct AskedVideos(Arc<watch::Sender<Line>>);

/// A video asked for, until this is let go of.
pub(crate) struct Asked {
    line: AskedVideos,
    source_id: MediaSourceId,
}

/// A pass holding models open, until this is let go of.
pub(crate) struct PassHolding(AskedVideos);

impl AskedVideos {
    /// Puts a video at the end of the line.
    pub(crate) fn ask(&self, source_id: MediaSourceId) -> Asked {
        self.0.send_modify(|line| line.asked.push(source_id));
        Asked { line: self.clone(), source_id }
    }

    pub(crate) fn any(&self) -> bool {
        !self.0.borrow().asked.is_empty()
    }

    /// Waits until some video is asked for.
    pub(crate) async fn until_any(&self) {
        self.until(|line| !line.asked.is_empty()).await;
    }

    /// Lets a pass open its models, unless a video was asked for: the two are
    /// decided at once, so neither can miss the other.
    pub(crate) fn pass_opens(&self) -> Option<PassHolding> {
        self.0
            .send_if_modified(|line| {
                let free = line.asked.is_empty();
                line.passes += usize::from(free);
                free
            })
            .then(|| PassHolding(self.clone()))
    }

    /// What a pass makes of one video, or nothing when that very video is
    /// asked for by itself meanwhile: it is left to whoever asked.
    pub(crate) async fn unless_asked<T>(&self, source_id: MediaSourceId, work: impl Future<Output = T>) -> Option<T> {
        tokio::select! {
            biased;
            () = self.until(|line| line.asked.contains(&source_id)) => None,
            done = work => Some(done),
        }
    }

    async fn until(&self, reached: impl FnMut(&Line) -> bool) {
        // Held by this very value, so it is there for as long as it is asked.
        let _ = self.0.subscribe().wait_for(reached).await;
    }
}

impl Asked {
    /// Whether the way is clear: nobody before it, no pass holding a model.
    pub(crate) fn is_its_turn(&self) -> bool {
        Self::is_the_turn_of(self.source_id, &self.line.0.borrow())
    }

    /// Waits for the way to be clear.
    pub(crate) async fn its_turn(&self) {
        self.line.until(|line| Self::is_the_turn_of(self.source_id, line)).await;
    }

    fn is_the_turn_of(source_id: MediaSourceId, line: &Line) -> bool {
        line.passes == 0 && line.asked.first() == Some(&source_id)
    }
}

impl Drop for Asked {
    fn drop(&mut self) {
        self.line.0.send_modify(|line| {
            if let Some(at) = line.asked.iter().position(|asked| *asked == self.source_id) {
                line.asked.remove(at);
            }
        });
    }
}

impl Drop for PassHolding {
    fn drop(&mut self) {
        self.0.0.send_modify(|line| line.passes -= 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_video_waits_for_the_pass_to_let_go_and_the_pass_for_the_video() {
        let line = AskedVideos::default();
        let pass = line.pass_opens().expect("nobody asked for anything");
        let asked = line.ask(MediaSourceId::new());
        assert!(!asked.is_its_turn());
        assert!(line.pass_opens().is_none());

        drop(pass);
        asked.its_turn().await;
        assert!(line.pass_opens().is_none(), "not until it is done");
        drop(asked);
        assert!(!line.any());
        assert!(line.pass_opens().is_some());
    }

    #[tokio::test]
    async fn videos_are_done_in_the_order_they_were_asked_for() {
        let line = AskedVideos::default();
        let [first, second, third] = [(); 3].map(|()| line.ask(MediaSourceId::new()));
        assert!(first.is_its_turn() && !second.is_its_turn() && !third.is_its_turn());
        // One given up on leaves the others in their order.
        drop(second);
        drop(first);
        third.its_turn().await;
    }

    #[tokio::test]
    async fn a_pass_leaves_the_very_video_somebody_asks_for_and_no_other() {
        let line = AskedVideos::default();
        let (this, other) = (MediaSourceId::new(), MediaSourceId::new());
        let _asked = line.ask(this);
        assert_eq!(line.unless_asked(other, async { 1 }).await, Some(1));
        assert_eq!(line.unless_asked(this, std::future::pending::<i32>()).await, None);
    }
}
