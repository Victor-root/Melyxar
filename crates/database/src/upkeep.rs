//! What the long passes over each file leave behind: where its picture can be
//! started, the little pictures of its bar, and the subtitles pulled out of it.
//!
//! Each pass asks here for the files still waiting on it and writes down what
//! it found, so a pass cut short picks up where it stopped.

use melyxar_core::id::{LibraryId, MediaSourceId, TrackId};
use melyxar_core::media::Track;
use melyxar_core::thumbnails::{Layout, Thumbnails};
use melyxar_core::time::{now, Millis};
use sqlx::Row;

use crate::analysis::insert_track;
use crate::convert::{parse_id, timestamp_to_text};
use crate::{Database, Result};

/// The condition that keeps a photo out of the readings made for what moves:
/// where a picture can be started, and the little pictures of the bar. A
/// photo has neither, and would fail both once per photo at every pass.
///
/// A macro rather than a constant so it can be written into a statement that
/// stays a plain piece of text.
macro_rules! a_moving_picture {
    () => {
        "AND NOT EXISTS (SELECT 1 FROM works
                          WHERE works.id = media_sources.work_id AND works.kind = 'photo')"
    };
}

/// The files of one library to be listened to by the model in use (`?2`): a
/// video with a voice track and no subtitle anybody wrote, that no model good
/// enough (`?3`, a list written as JSON) has listened to. One that already has
/// words, inside it, beside it or downloaded, has no use for more, and a photo
/// has no sound. One this very model failed on time after time is left alone.
///
/// A macro for the same reason as the one above, and so that the list and the
/// count ask the same question: the screen adds what is done to what is
/// waiting, and the two must describe one set.
macro_rules! awaiting_listening {
    () => {
        "FROM media_sources
         JOIN library_roots ON library_roots.id = media_sources.root_id
         LEFT JOIN media_source_speech
                ON media_source_speech.source_id = media_sources.id
         LEFT JOIN media_source_speech_failures
                ON media_source_speech_failures.source_id = media_sources.id
               AND media_source_speech_failures.tried_by = ?2
         WHERE library_roots.library_id = ?1
           AND media_sources.analysed_at IS NOT NULL
           AND media_sources.missing_since IS NULL
           AND coalesce(media_source_speech.heard_by, '') NOT IN (SELECT value FROM json_each(?3))
           AND coalesce(media_source_speech_failures.times, 0) < 3
           AND EXISTS (SELECT 1 FROM tracks
                        WHERE tracks.source_id = media_sources.id AND tracks.kind = 'video')
           AND EXISTS (SELECT 1 FROM tracks
                        WHERE tracks.source_id = media_sources.id AND tracks.kind = 'audio')
           AND NOT EXISTS (SELECT 1 FROM tracks
                            WHERE tracks.source_id = media_sources.id AND tracks.kind = 'subtitle'
                              AND tracks.is_generated = 0)"
    };
}

/// The listening a video is to have.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WantedListening {
    /// The model that would do it.
    pub by: &'static str,
    /// The models whose work is good enough not to be done again, that one
    /// among them.
    pub good_enough: Vec<&'static str>,
}

/// The files of one library whose subtitle written by listening has no
/// translation yet, or none as good as the one asked for: into the language
/// wanted (`?2`), by one of the models good enough (`?3`, a list written as
/// JSON). One heard in that very language has nothing to translate.
///
/// Among those of one library or one alone, as `$among` says of `?1`.
///
/// A macro for the same reason as the one above: the list and the count ask
/// the same question.
macro_rules! awaiting_translation {
    ($among:literal) => {
        concat!("FROM media_source_speech
         JOIN media_sources ON media_sources.id = media_source_speech.source_id
         JOIN library_roots ON library_roots.id = media_sources.root_id
         JOIN tracks ON tracks.source_id = media_sources.id
                    AND tracks.kind = 'subtitle'
                    AND tracks.is_generated = 1
                    AND tracks.downloaded_file IS NOT NULL
         WHERE ", $among, " = ?1
           AND media_sources.missing_since IS NULL
           AND media_source_speech.lines > 0
           AND coalesce(tracks.language, '') <> ?2
           AND NOT (coalesce(media_source_speech.translated_into, '') = ?2
                    AND media_source_speech.translated_by IN (SELECT value FROM json_each(?3)))")
    };
}

/// The translation a subtitle written by listening is to have.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WantedTranslation {
    /// The language it is into, as a track says it.
    pub language: String,
    /// The models whose work is good enough not to be done again.
    pub good_enough: Vec<&'static str>,
}

/// A list of models, the way a query takes one.
fn as_a_list(models: &[&str]) -> String {
    serde_json::Value::from(models).to_string()
}

impl Database {
    /// Keeps where the picture of one file can be started.
    ///
    /// Replaces whatever was there: a file read again has been read again, and
    /// two answers about the same file are one answer too many.
    pub async fn store_key_frames(
        &self,
        source_id: MediaSourceId,
        positions: &[Millis],
    ) -> Result<()> {
        sqlx::query(
            "INSERT INTO media_source_key_frames (source_id, positions_ms, counted, read_at)
             VALUES (?, ?, ?, ?)
             ON CONFLICT (source_id) DO UPDATE
             SET positions_ms = excluded.positions_ms,
                 counted = excluded.counted,
                 read_at = excluded.read_at",
        )
        .bind(source_id.to_db_string())
        .bind(write_positions(positions))
        .bind(positions.len() as i64)
        .bind(timestamp_to_text(now()))
        .execute(self.writer())
        .await?;
        Ok(())
    }

    /// Where the picture of one file can be started, when it has been read.
    pub async fn key_frames_of(&self, source_id: MediaSourceId) -> Result<Option<Vec<Millis>>> {
        let row =
            sqlx::query("SELECT positions_ms FROM media_source_key_frames WHERE source_id = ?")
                .bind(source_id.to_db_string())
                .fetch_optional(self.reader())
                .await?;

        let Some(row) = row else {
            return Ok(None);
        };
        let written: String = row.try_get("positions_ms")?;
        Ok(Some(read_positions(&written)))
    }

    /// Files that have been described but never read for where they can be
    /// started, oldest first, a few at a time.
    ///
    /// Reading one means reading the whole file through once, so this is a
    /// background pass bounded like the analysis, and it is picked up again by
    /// the next one rather than run to the end in a single sitting.
    pub async fn sources_without_key_frames(
        &self,
        library_id: LibraryId,
        limit: i64,
    ) -> Result<Vec<MediaSourceId>> {
        let rows = sqlx::query(concat!(
            "SELECT media_sources.id
             FROM media_sources
             JOIN library_roots ON library_roots.id = media_sources.root_id
             LEFT JOIN media_source_key_frames
                    ON media_source_key_frames.source_id = media_sources.id
             WHERE library_roots.library_id = ?
               AND media_sources.analysed_at IS NOT NULL
               AND media_sources.missing_since IS NULL
               AND (media_source_key_frames.source_id IS NULL
                    OR media_source_key_frames.ends_read_at IS NULL)
               ",
            a_moving_picture!(),
            "
             ORDER BY media_sources.added_at
             LIMIT ?",
        ))
        .bind(library_id.to_db_string())
        .bind(limit)
        .fetch_all(self.reader())
        .await?;

        rows.into_iter()
            .map(|row| parse_id(&row.try_get::<String, _>("id")?))
            .collect()
    }

    /// How many files of one library are still waiting to be read for where
    /// their picture can be started.
    ///
    /// Counted rather than worked out from a batch: the reading is done a few
    /// files at a time so that a library of a hundred thousand never becomes a
    /// hundred thousand rows in memory, and a bar sized on one batch would
    /// reach its end several times over. This is also what the upkeep screen
    /// shows when nothing is running, which is the moment somebody wants to
    /// know whether there is anything left to do at all.
    pub async fn count_awaiting_key_frames(&self, library_id: LibraryId) -> Result<i64> {
        let row: (i64,) = sqlx::query_as(concat!(
            "SELECT count(*)
             FROM media_sources
             JOIN library_roots ON library_roots.id = media_sources.root_id
             LEFT JOIN media_source_key_frames
                    ON media_source_key_frames.source_id = media_sources.id
             WHERE library_roots.library_id = ?
               AND media_sources.analysed_at IS NOT NULL
               AND media_sources.missing_since IS NULL
               AND (media_source_key_frames.source_id IS NULL
                    OR media_source_key_frames.ends_read_at IS NULL)
               ",
            a_moving_picture!()
        ))
        .bind(library_id.to_db_string())
        .fetch_one(self.reader())
        .await?;
        Ok(row.0)
    }

    /// How many files of one library have already been read for where their
    /// picture can be started.
    ///
    /// Counted so that a scan can say how far the whole pass has got rather
    /// than how far this one run of it has. A pass that picks up where it left
    /// off and one that starts again from nothing look exactly alike from a
    /// bar that always begins at zero.
    ///
    /// Over the same films the count of what is waiting is taken over: the two
    /// are added together to make a total, and a file read once and since taken
    /// off the disk was counted by one of them and not the other, so the total
    /// described a set neither of them did.
    pub async fn count_read_for_key_frames(&self, library_id: LibraryId) -> Result<i64> {
        let row: (i64,) = sqlx::query_as(
            "SELECT count(*)
             FROM media_source_key_frames
             JOIN media_sources ON media_sources.id = media_source_key_frames.source_id
             JOIN library_roots ON library_roots.id = media_sources.root_id
             WHERE library_roots.library_id = ?
               AND media_sources.analysed_at IS NOT NULL
               AND media_sources.missing_since IS NULL
               AND media_source_key_frames.ends_read_at IS NOT NULL",
        )
        .bind(library_id.to_db_string())
        .fetch_one(self.reader())
        .await?;
        Ok(row.0)
    }

    /// Keeps where one film was found to really end, once it has been read
    /// for it, and puts its duration right when it claimed more.
    ///
    /// `lasts` is what the film was found to last when that is less than it
    /// said, and nothing otherwise: the length a file gives is kept whenever
    /// it is not shown to be wrong.
    pub async fn store_where_the_film_ends(
        &self,
        source_id: MediaSourceId,
        lasts: Option<Millis>,
    ) -> Result<()> {
        let mut transaction = self.begin().await?;
        if let Some(lasts) = lasts {
            sqlx::query("UPDATE media_sources SET duration_ms = ? WHERE id = ?")
                .bind(lasts.get())
                .bind(source_id.to_db_string())
                .execute(&mut *transaction)
                .await?;
        }
        sqlx::query("UPDATE media_source_key_frames SET ends_read_at = ? WHERE source_id = ?")
            .bind(timestamp_to_text(now()))
            .bind(source_id.to_db_string())
            .execute(&mut *transaction)
            .await?;
        transaction.commit().await?;
        Ok(())
    }

    /// Keeps what a reading of one film gave for the bar somebody drags along.
    ///
    /// Replaces whatever was there: a film read again has been read again.
    /// Nothing counted is kept as well as anything else, because it is an
    /// answer about the file rather than a failure to have one.
    pub async fn store_thumbnails(
        &self,
        source_id: MediaSourceId,
        made: &Thumbnails,
    ) -> Result<()> {
        sqlx::query(
            "INSERT INTO media_source_thumbnails
                 (source_id, every_ms, thumbnail_width, thumbnail_height,
                  columns_per_sheet, rows_per_sheet, counted, sheets, made_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT (source_id) DO UPDATE
             SET every_ms = excluded.every_ms,
                 thumbnail_width = excluded.thumbnail_width,
                 thumbnail_height = excluded.thumbnail_height,
                 columns_per_sheet = excluded.columns_per_sheet,
                 rows_per_sheet = excluded.rows_per_sheet,
                 counted = excluded.counted,
                 sheets = excluded.sheets,
                 made_at = excluded.made_at",
        )
        .bind(source_id.to_db_string())
        .bind(made.every.get())
        .bind(made.width as i64)
        .bind(made.height as i64)
        .bind(made.columns as i64)
        .bind(made.rows as i64)
        .bind(made.counted as i64)
        .bind(made.sheets as i64)
        .bind(timestamp_to_text(now()))
        .execute(self.writer())
        .await?;
        Ok(())
    }

    /// What one film has for the bar, when it has been read for it.
    pub async fn thumbnails_of(&self, source_id: MediaSourceId) -> Result<Option<Thumbnails>> {
        let row = sqlx::query(
            "SELECT every_ms, thumbnail_width, thumbnail_height, columns_per_sheet,
                    rows_per_sheet, counted, sheets
             FROM media_source_thumbnails
             WHERE source_id = ?",
        )
        .bind(source_id.to_db_string())
        .fetch_optional(self.reader())
        .await?;

        let Some(row) = row else {
            return Ok(None);
        };
        Ok(Some(Thumbnails {
            every: Millis::new(row.try_get("every_ms")?),
            width: row.try_get::<i64, _>("thumbnail_width")? as u32,
            height: row.try_get::<i64, _>("thumbnail_height")? as u32,
            columns: row.try_get::<i64, _>("columns_per_sheet")? as u32,
            rows: row.try_get::<i64, _>("rows_per_sheet")? as u32,
            counted: row.try_get::<i64, _>("counted")? as u32,
            sheets: row.try_get::<i64, _>("sheets")? as u32,
        }))
    }

    /// Forgets what a film gave for its bar, so it is read for it again.
    ///
    /// For the one case the table cannot see: a cache emptied by hand. The row
    /// then says a film has thumbnails that are not on the disk, and nothing
    /// would ever put them back, because being written down is exactly what
    /// keeps a film out of the pass that makes them.
    pub async fn forget_thumbnails(&self, source_id: MediaSourceId) -> Result<()> {
        sqlx::query("DELETE FROM media_source_thumbnails WHERE source_id = ?")
            .bind(source_id.to_db_string())
            .execute(self.writer())
            .await?;
        Ok(())
    }

    /// Files whose thumbnails are missing or were made to another shape,
    /// oldest first, a few at a time.
    ///
    /// The shape is part of the question rather than checked afterwards:
    /// change the interval and every film stops matching, which is exactly
    /// when they all have to be made again.
    pub async fn sources_without_thumbnails(
        &self,
        library_id: LibraryId,
        wanted: Layout,
        limit: i64,
    ) -> Result<Vec<MediaSourceId>> {
        let rows = sqlx::query(concat!(
            "SELECT media_sources.id
             FROM media_sources
             JOIN library_roots ON library_roots.id = media_sources.root_id
             LEFT JOIN media_source_thumbnails
                    ON media_source_thumbnails.source_id = media_sources.id
                   AND media_source_thumbnails.every_ms = ?
                   AND media_source_thumbnails.rows_per_sheet = ?
                   AND media_source_thumbnails.columns_per_sheet = ?
             WHERE library_roots.library_id = ?
               AND media_sources.analysed_at IS NOT NULL
               AND media_sources.missing_since IS NULL
               AND media_source_thumbnails.source_id IS NULL
               ",
            a_moving_picture!(),
            "
             ORDER BY media_sources.added_at
             LIMIT ?",
        ))
        .bind(wanted.every.get())
        .bind(wanted.rows as i64)
        .bind(wanted.columns as i64)
        .bind(library_id.to_db_string())
        .bind(limit)
        .fetch_all(self.reader())
        .await?;

        rows.into_iter()
            .map(|row| parse_id(&row.try_get::<String, _>("id")?))
            .collect()
    }

    /// How many files of one library are still waiting for thumbnails of this
    /// shape.
    ///
    /// Counted for the same reason as the reading before it, and with the
    /// shape part of the question rather than checked afterwards: change the
    /// interval and every film is waiting again, which is exactly when the
    /// number matters.
    pub async fn count_awaiting_thumbnails(
        &self,
        library_id: LibraryId,
        wanted: Layout,
    ) -> Result<i64> {
        let row: (i64,) = sqlx::query_as(concat!(
            "SELECT count(*)
             FROM media_sources
             JOIN library_roots ON library_roots.id = media_sources.root_id
             LEFT JOIN media_source_thumbnails
                    ON media_source_thumbnails.source_id = media_sources.id
                   AND media_source_thumbnails.every_ms = ?
                   AND media_source_thumbnails.rows_per_sheet = ?
                   AND media_source_thumbnails.columns_per_sheet = ?
             WHERE library_roots.library_id = ?
               AND media_sources.analysed_at IS NOT NULL
               AND media_sources.missing_since IS NULL
               AND media_source_thumbnails.source_id IS NULL
               ",
            a_moving_picture!()
        ))
        .bind(wanted.every.get())
        .bind(wanted.rows as i64)
        .bind(wanted.columns as i64)
        .bind(library_id.to_db_string())
        .fetch_one(self.reader())
        .await?;
        Ok(row.0)
    }

    /// How many files of one library already have thumbnails of this shape.
    ///
    /// Counted so a scan says how far the whole pass has got rather than how
    /// far this one run of it has: a pass picking up where it left off and one
    /// starting again from nothing look alike from a bar that begins at zero.
    pub async fn count_made_thumbnails(
        &self,
        library_id: LibraryId,
        wanted: Layout,
    ) -> Result<i64> {
        let row: (i64,) = sqlx::query_as(
            "SELECT count(*)
             FROM media_source_thumbnails
             JOIN media_sources ON media_sources.id = media_source_thumbnails.source_id
             JOIN library_roots ON library_roots.id = media_sources.root_id
             WHERE library_roots.library_id = ?
               AND media_sources.analysed_at IS NOT NULL
               AND media_sources.missing_since IS NULL
               AND media_source_thumbnails.every_ms = ?
               AND media_source_thumbnails.rows_per_sheet = ?
               AND media_source_thumbnails.columns_per_sheet = ?",
        )
        .bind(library_id.to_db_string())
        .bind(wanted.every.get())
        .bind(wanted.rows as i64)
        .bind(wanted.columns as i64)
        .fetch_one(self.reader())
        .await?;
        Ok(row.0)
    }

    /// Keeps that one file has had its subtitles made of words pulled out.
    ///
    /// Replaces whatever was there, for the same reason as the key frames: a
    /// file read again has been read again.
    pub async fn store_pulled_out_subtitles(
        &self,
        source_id: MediaSourceId,
        pulled_out: usize,
    ) -> Result<()> {
        sqlx::query(
            "INSERT INTO media_source_subtitles (source_id, pulled_out, read_at)
             VALUES (?, ?, ?)
             ON CONFLICT (source_id) DO UPDATE
             SET pulled_out = excluded.pulled_out,
                 read_at = excluded.read_at",
        )
        .bind(source_id.to_db_string())
        .bind(pulled_out as i64)
        .bind(timestamp_to_text(now()))
        .execute(self.writer())
        .await?;
        Ok(())
    }

    /// Forgets every answer about subtitles pulled out, for every library.
    ///
    /// What was pulled out lives in the cache, which anybody may empty. The
    /// two have to be emptied together: a row left behind says a film is done
    /// when its words are no longer anywhere, and the upkeep would never pull
    /// them out again. Answers how many files went back into the queue.
    pub async fn forget_pulled_out_subtitles(&self) -> Result<u64> {
        let done = sqlx::query("DELETE FROM media_source_subtitles")
            .execute(self.writer())
            .await?;
        Ok(done.rows_affected())
    }

    /// Files carrying subtitles made of words that nobody has pulled out yet,
    /// oldest first, a few at a time.
    ///
    /// Only files that carry such a track inside them. A film with none, and a
    /// film whose only subtitles are pictures or files of their own, has
    /// nothing to pull out and never enters this queue: picture subtitles are
    /// painted into the film at the moment it is watched, and a subtitle in a
    /// file of its own is already the file it would be pulled out into.
    pub async fn sources_without_pulled_out_subtitles(
        &self,
        library_id: LibraryId,
        limit: i64,
    ) -> Result<Vec<MediaSourceId>> {
        let rows = sqlx::query(
            "SELECT media_sources.id
             FROM media_sources
             JOIN library_roots ON library_roots.id = media_sources.root_id
             LEFT JOIN media_source_subtitles
                    ON media_source_subtitles.source_id = media_sources.id
             WHERE library_roots.library_id = ?
               AND media_sources.analysed_at IS NOT NULL
               AND media_sources.missing_since IS NULL
               AND media_source_subtitles.source_id IS NULL
               AND EXISTS (
                   SELECT 1 FROM tracks
                   WHERE tracks.source_id = media_sources.id
                     AND tracks.kind = 'subtitle'
                     AND tracks.subtitle_layout = 'text'
                     AND tracks.is_external = 0
               )
             ORDER BY media_sources.added_at
             LIMIT ?",
        )
        .bind(library_id.to_db_string())
        .bind(limit)
        .fetch_all(self.reader())
        .await?;

        rows.into_iter()
            .map(|row| parse_id(&row.try_get::<String, _>("id")?))
            .collect()
    }

    /// How many files of one library are still waiting for their words.
    pub async fn count_awaiting_pulled_out_subtitles(&self, library_id: LibraryId) -> Result<i64> {
        let row: (i64,) = sqlx::query_as(
            "SELECT count(*)
             FROM media_sources
             JOIN library_roots ON library_roots.id = media_sources.root_id
             LEFT JOIN media_source_subtitles
                    ON media_source_subtitles.source_id = media_sources.id
             WHERE library_roots.library_id = ?
               AND media_sources.analysed_at IS NOT NULL
               AND media_sources.missing_since IS NULL
               AND media_source_subtitles.source_id IS NULL
               AND EXISTS (
                   SELECT 1 FROM tracks
                   WHERE tracks.source_id = media_sources.id
                     AND tracks.kind = 'subtitle'
                     AND tracks.subtitle_layout = 'text'
                     AND tracks.is_external = 0
               )",
        )
        .bind(library_id.to_db_string())
        .fetch_one(self.reader())
        .await?;
        Ok(row.0)
    }

    /// How many files of one library have had their words pulled out already.
    pub async fn count_with_pulled_out_subtitles(&self, library_id: LibraryId) -> Result<i64> {
        let row: (i64,) = sqlx::query_as(
            "SELECT count(*)
             FROM media_source_subtitles
             JOIN media_sources ON media_sources.id = media_source_subtitles.source_id
             JOIN library_roots ON library_roots.id = media_sources.root_id
             WHERE library_roots.library_id = ?
               AND media_sources.analysed_at IS NOT NULL
               AND media_sources.missing_since IS NULL",
        )
        .bind(library_id.to_db_string())
        .fetch_one(self.reader())
        .await?;
        Ok(row.0)
    }

    /// Files waiting to be listened to, oldest first.
    pub async fn sources_awaiting_listening(
        &self,
        library_id: LibraryId,
        wanted: &WantedListening,
    ) -> Result<Vec<MediaSourceId>> {
        let rows = sqlx::query(concat!(
            "SELECT media_sources.id ",
            awaiting_listening!(),
            " ORDER BY media_sources.added_at"
        ))
        .bind(library_id.to_db_string())
        .bind(wanted.by)
        .bind(as_a_list(&wanted.good_enough))
        .fetch_all(self.reader())
        .await?;
        rows.into_iter()
            .map(|row| parse_id(&row.try_get::<String, _>("id")?))
            .collect()
    }

    /// How many files of one library are waiting to be listened to.
    pub async fn count_awaiting_listening(&self, library_id: LibraryId, wanted: &WantedListening) -> Result<i64> {
        let row: (i64,) = sqlx::query_as(concat!("SELECT count(*) ", awaiting_listening!()))
            .bind(library_id.to_db_string())
            .bind(wanted.by)
            .bind(as_a_list(&wanted.good_enough))
            .fetch_one(self.reader())
            .await?;
        Ok(row.0)
    }

    /// How many files of one library have been listened to already by a model
    /// good enough, over the same files the count of those waiting looks at:
    /// what is off the disk is neither.
    pub async fn count_listened_to(&self, library_id: LibraryId, wanted: &WantedListening) -> Result<i64> {
        let row: (i64,) = sqlx::query_as(
            "SELECT count(*)
             FROM media_source_speech
             JOIN media_sources ON media_sources.id = media_source_speech.source_id
             JOIN library_roots ON library_roots.id = media_sources.root_id
             WHERE library_roots.library_id = ?
               AND media_sources.analysed_at IS NOT NULL
               AND media_sources.missing_since IS NULL
               AND media_source_speech.heard_by IN (SELECT value FROM json_each(?))",
        )
        .bind(library_id.to_db_string())
        .bind(as_a_list(&wanted.good_enough))
        .fetch_one(self.reader())
        .await?;
        Ok(row.0)
    }

    /// Keeps what listening to one file gave, in place of what it gave before,
    /// its translation included. No subtitle is an answer: a file with no
    /// voice in it is written down as done, and never listened to again for
    /// nothing. Answers each track taken away and the name of its file, for
    /// the caller to delete.
    pub async fn store_listening(
        &self,
        source_id: MediaSourceId,
        by: &str,
        lines: usize,
        track: Option<&Track>,
    ) -> Result<Vec<(TrackId, String)>> {
        let mut transaction = self.begin().await?;
        let taken = take_generated_tracks(&mut transaction, source_id, Taken::All).await?;
        if let Some(track) = track {
            insert_track(&mut transaction, source_id, track).await?;
        }
        sqlx::query(
            "INSERT INTO media_source_speech (source_id, lines, made_at, heard_by)
             VALUES (?, ?, ?, ?)
             ON CONFLICT (source_id) DO UPDATE
             SET lines = excluded.lines, made_at = excluded.made_at, heard_by = excluded.heard_by,
                 translated_into = NULL, translated_by = NULL",
        )
        .bind(source_id.to_db_string())
        .bind(lines as i64)
        .bind(timestamp_to_text(now()))
        .bind(by)
        .execute(&mut *transaction)
        .await?;
        forget_failed_listenings(&mut transaction, source_id).await?;
        transaction.commit().await?;
        Ok(taken)
    }

    /// How many lines listening to this one file gave, when a model good enough
    /// did it.
    pub async fn lines_heard_in(&self, source_id: MediaSourceId, wanted: &WantedListening) -> Result<Option<i64>> {
        Ok(sqlx::query_scalar(
            "SELECT lines FROM media_source_speech
             WHERE source_id = ? AND heard_by IN (SELECT value FROM json_each(?))",
        )
        .bind(source_id.to_db_string())
        .bind(as_a_list(&wanted.good_enough))
        .fetch_optional(self.reader())
        .await?)
    }

    /// Counts one more time this model could not listen to a file.
    pub async fn note_failed_listening(&self, source_id: MediaSourceId, by: &str) -> Result<()> {
        sqlx::query(
            "INSERT INTO media_source_speech_failures (source_id, tried_by, times)
             VALUES (?, ?, 1)
             ON CONFLICT (source_id) DO UPDATE
             SET times = CASE WHEN tried_by = excluded.tried_by THEN times + 1 ELSE 1 END,
                 tried_by = excluded.tried_by",
        )
        .bind(source_id.to_db_string())
        .bind(by)
        .execute(self.writer())
        .await?;
        Ok(())
    }

    /// The subtitles written by listening that wait for this translation,
    /// oldest first: the file each is kept in, with the video it belongs to.
    pub async fn subtitles_awaiting_translation(
        &self,
        library_id: LibraryId,
        wanted: &WantedTranslation,
    ) -> Result<Vec<(MediaSourceId, String)>> {
        let rows = sqlx::query(concat!(
            "SELECT media_sources.id, tracks.downloaded_file ",
            awaiting_translation!("library_roots.library_id"),
            " ORDER BY media_sources.added_at"
        ))
        .bind(library_id.to_db_string())
        .bind(&wanted.language)
        .bind(as_a_list(&wanted.good_enough))
        .fetch_all(self.reader())
        .await?;
        rows.into_iter()
            .map(|row| Ok((parse_id(&row.try_get::<String, _>("id")?)?, row.try_get("downloaded_file")?)))
            .collect()
    }

    /// How many videos of one library are waiting to have their subtitle
    /// translated.
    pub async fn count_awaiting_translation(&self, library_id: LibraryId, wanted: &WantedTranslation) -> Result<i64> {
        let row: (i64,) =
            sqlx::query_as(concat!(
                "SELECT count(DISTINCT media_sources.id) ",
                awaiting_translation!("library_roots.library_id")
            ))
            .bind(library_id.to_db_string())
            .bind(&wanted.language)
            .bind(as_a_list(&wanted.good_enough))
            .fetch_one(self.reader())
            .await?;
        Ok(row.0)
    }

    /// The file of the subtitle listening wrote for this one video, when it
    /// waits for this translation.
    pub async fn subtitle_awaiting_translation(
        &self,
        source_id: MediaSourceId,
        wanted: &WantedTranslation,
    ) -> Result<Option<String>> {
        Ok(sqlx::query_scalar(concat!("SELECT tracks.downloaded_file ", awaiting_translation!("media_sources.id")))
            .bind(source_id.to_db_string())
            .bind(&wanted.language)
            .bind(as_a_list(&wanted.good_enough))
            .fetch_optional(self.reader())
            .await?)
    }

    /// Keeps the translation of the subtitle one video was heard in, in place
    /// of the one it had, or that there is nothing to translate in it: either
    /// way it is not asked again. Answers each track taken away and the name
    /// of its file, for the caller to delete.
    pub async fn store_translation(
        &self,
        source_id: MediaSourceId,
        into: &str,
        by: &str,
        track: Option<&Track>,
    ) -> Result<Vec<(TrackId, String)>> {
        let mut transaction = self.begin().await?;
        let taken = take_generated_tracks(&mut transaction, source_id, Taken::Translated).await?;
        if let Some(track) = track {
            insert_track(&mut transaction, source_id, track).await?;
        }
        sqlx::query("UPDATE media_source_speech SET translated_into = ?, translated_by = ? WHERE source_id = ?")
            .bind(into)
            .bind(by)
            .bind(source_id.to_db_string())
            .execute(&mut *transaction)
            .await?;
        transaction.commit().await?;
        Ok(taken)
    }

    /// Forgets that this file was listened to, so that it is listened to
    /// again: the subtitles listening wrote for it, the translation with them,
    /// are taken away and the mark that it was done is cleared. Answers each
    /// track taken and the name of its file, for the caller to delete.
    pub async fn forget_listening(&self, source_id: MediaSourceId) -> Result<Vec<(TrackId, String)>> {
        let mut transaction = self.begin().await?;
        let taken = take_generated_tracks(&mut transaction, source_id, Taken::All).await?;
        sqlx::query("DELETE FROM media_source_speech WHERE source_id = ?")
            .bind(source_id.to_db_string())
            .execute(&mut *transaction)
            .await?;
        forget_failed_listenings(&mut transaction, source_id).await?;
        transaction.commit().await?;
        Ok(taken)
    }
}

/// Lets a file be tried again as if it never had been.
async fn forget_failed_listenings(
    transaction: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    source_id: MediaSourceId,
) -> Result<()> {
    sqlx::query("DELETE FROM media_source_speech_failures WHERE source_id = ?")
        .bind(source_id.to_db_string())
        .execute(&mut **transaction)
        .await?;
    Ok(())
}

/// Has a file that changed listened to again. What was heard in the copy that
/// is gone stays until then: words a little off are better than none.
pub(crate) async fn doubt_the_listening(
    transaction: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    source_id: MediaSourceId,
) -> Result<()> {
    sqlx::query("UPDATE media_source_speech SET heard_by = NULL WHERE source_id = ?")
        .bind(source_id.to_db_string())
        .execute(&mut **transaction)
        .await?;
    forget_failed_listenings(transaction, source_id).await
}

/// Which of the subtitles the server wrote itself are taken away.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Taken {
    /// The one heard, and its translation with it.
    All,
    /// The translation alone.
    Translated,
}

/// Takes away subtitles the server wrote for a source, and answers each track
/// with the name of its file.
async fn take_generated_tracks(
    transaction: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    source_id: MediaSourceId,
    which: Taken,
) -> Result<Vec<(TrackId, String)>> {
    let least = match which {
        Taken::All => 1,
        Taken::Translated => 2,
    };
    sqlx::query(
        "DELETE FROM tracks
          WHERE source_id = ? AND is_generated >= ? AND downloaded_file IS NOT NULL
         RETURNING id, downloaded_file",
    )
    .bind(source_id.to_db_string())
    .bind(least)
    .fetch_all(&mut **transaction)
    .await?
    .iter()
    .map(|row| Ok((parse_id(&row.try_get::<String, _>("id")?)?, row.try_get("downloaded_file")?)))
    .collect()
}

/// Writes a list of positions the way the column holds them.
///
/// Ascending milliseconds separated by commas. Plain text rather than packed
/// bytes: a thousand of them is ten kilobytes, they are only ever read whole,
/// and a column somebody can read with their eyes is a column that can be
/// looked at when something goes wrong.
fn write_positions(positions: &[Millis]) -> String {
    positions
        .iter()
        .map(|position| position.get().to_string())
        .collect::<Vec<_>>()
        .join(",")
}

/// Reads that list back, leaving out anything that is not a number.
///
/// A position nobody can read is left out rather than guessed at: a boundary
/// invented here is a segment beginning where there is no picture.
fn read_positions(written: &str) -> Vec<Millis> {
    written
        .split(',')
        .filter_map(|value| value.trim().parse().ok())
        .map(Millis::new)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    use melyxar_core::id::{LibraryRootId, TrackId};
    use melyxar_core::library::LibraryKind;
    use melyxar_core::media::{Generated, SubtitleDetails, SubtitleLayout, TrackKind};

    use crate::catalogue::tests::{library, video_track, work_with_source};
    use crate::catalogue::SourceAnalysis;

    #[tokio::test]
    async fn where_a_film_can_be_started_is_kept_and_read_back() {
        let (database, library_id, root_id) = library().await;
        let (_, source_id) =
            work_with_source(&database, library_id, root_id, "Quiet.Harbour.2019.mkv").await;

        assert_eq!(
            database.key_frames_of(source_id).await.expect("read"),
            None,
            "nothing has read this file for where it can be started"
        );

        let found = vec![Millis::new(0), Millis::new(10_010), Millis::new(20_020)];
        database
            .store_key_frames(source_id, &found)
            .await
            .expect("kept");
        assert_eq!(
            database.key_frames_of(source_id).await.expect("read"),
            Some(found)
        );

        // Read again is read again: two answers about one file is one answer
        // too many.
        let again = vec![Millis::new(0), Millis::new(4_004)];
        database
            .store_key_frames(source_id, &again)
            .await
            .expect("kept");
        assert_eq!(
            database.key_frames_of(source_id).await.expect("read"),
            Some(again)
        );
    }

    /// A film that has been described, which is what both long passes wait
    /// for.
    async fn a_described_film(
        database: &Database,
        library_id: LibraryId,
        root_id: LibraryRootId,
        name: &str,
    ) -> MediaSourceId {
        let (_, source_id) = work_with_source(database, library_id, root_id, name).await;
        database
            .store_analysis(
                source_id,
                &SourceAnalysis {
                    container: Some("matroska,webm".to_string()),
                    duration: Some(Millis::new(7_200_000)),
                    overall_bitrate: None,
                },
                &[],
                &[],
            )
            .await
            .expect("analysis stored");
        source_id
    }

    /// Reads one film for its key frames and for where it ends, as the
    /// upkeep does, finding that it holds what it claims.
    async fn read_through(database: &Database, source_id: MediaSourceId, key_frames: &[Millis]) {
        database
            .store_key_frames(source_id, key_frames)
            .await
            .expect("kept");
        database
            .store_where_the_film_ends(source_id, None)
            .await
            .expect("kept");
    }

    fn every_ten_seconds() -> Layout {
        Layout {
            every: Millis::new(10_000),
            height: 180,
            columns: 10,
            rows: 10,
        }
    }

    fn made(counted: u32) -> Thumbnails {
        Thumbnails {
            every: Millis::new(10_000),
            width: 320,
            height: 180,
            columns: 10,
            rows: 10,
            counted,
            sheets: counted.div_ceil(100),
        }
    }

    #[tokio::test]
    async fn the_thumbnails_of_a_film_are_kept_and_read_back_whole() {
        let (database, library_id, root_id) = library().await;
        let source_id =
            a_described_film(&database, library_id, root_id, "Quiet.Harbour.2019.mkv").await;

        assert_eq!(
            database.thumbnails_of(source_id).await.expect("read"),
            None,
            "nothing has read this film for the bar"
        );

        let first = made(720);
        database
            .store_thumbnails(source_id, &first)
            .await
            .expect("kept");
        assert_eq!(
            database.thumbnails_of(source_id).await.expect("read"),
            Some(first)
        );

        // Read again is read again: two answers about one file is one answer
        // too many.
        let again = made(430);
        database
            .store_thumbnails(source_id, &again)
            .await
            .expect("kept");
        assert_eq!(
            database.thumbnails_of(source_id).await.expect("read"),
            Some(again)
        );
    }

    #[tokio::test]
    async fn a_film_without_thumbnails_is_offered_up_once() {
        let (database, library_id, root_id) = library().await;
        let (_, undescribed) =
            work_with_source(&database, library_id, root_id, "Quiet.Harbour.2019.mkv").await;

        assert!(
            database
                .sources_without_thumbnails(library_id, every_ten_seconds(), 10)
                .await
                .expect("read")
                .is_empty(),
            "nothing has described this file yet, so there is nothing to read it for"
        );
        assert_eq!(
            database
                .count_made_thumbnails(library_id, every_ten_seconds())
                .await
                .expect("read"),
            0
        );

        let source_id =
            a_described_film(&database, library_id, root_id, "The.Long.Wait.2004.mkv").await;
        assert_eq!(
            database
                .sources_without_thumbnails(library_id, every_ten_seconds(), 10)
                .await
                .expect("read"),
            vec![source_id],
            "only the one that has been described"
        );
        assert_ne!(source_id, undescribed);

        database
            .store_thumbnails(source_id, &made(720))
            .await
            .expect("kept");
        assert!(
            database
                .sources_without_thumbnails(library_id, every_ten_seconds(), 10)
                .await
                .expect("read")
                .is_empty(),
            "a film read once is not read again"
        );
        assert_eq!(
            database
                .count_made_thumbnails(library_id, every_ten_seconds())
                .await
                .expect("read"),
            1
        );
    }

    #[tokio::test]
    async fn a_cache_emptied_by_hand_puts_the_film_back_in_the_queue() {
        // Being written down is exactly what keeps a film out of the pass that
        // makes them, so a row left behind by a cache emptied by hand is a
        // film whose bar stays bare for ever.
        let (database, library_id, root_id) = library().await;
        let source_id =
            a_described_film(&database, library_id, root_id, "Quiet.Harbour.2019.mkv").await;
        database
            .store_thumbnails(source_id, &made(720))
            .await
            .expect("kept");
        assert!(database
            .sources_without_thumbnails(library_id, every_ten_seconds(), 10)
            .await
            .expect("read")
            .is_empty());

        database
            .forget_thumbnails(source_id)
            .await
            .expect("forgotten");
        assert_eq!(database.thumbnails_of(source_id).await.expect("read"), None);
        assert_eq!(
            database
                .sources_without_thumbnails(library_id, every_ten_seconds(), 10)
                .await
                .expect("read"),
            vec![source_id]
        );
    }

    #[tokio::test]
    async fn a_film_that_gave_up_nothing_is_never_read_through_again() {
        // There are files in a film folder that hold no picture. Nought is an
        // answer about the file, and reading a whole file again to be told the
        // same nothing is the most expensive way to learn it.
        let (database, library_id, root_id) = library().await;
        let source_id =
            a_described_film(&database, library_id, root_id, "Quiet.Harbour.2019.mkv").await;

        database
            .store_thumbnails(source_id, &made(0))
            .await
            .expect("kept");
        assert!(database
            .sources_without_thumbnails(library_id, every_ten_seconds(), 10)
            .await
            .expect("read")
            .is_empty());
    }

    #[tokio::test]
    async fn films_made_to_another_shape_are_offered_up_again() {
        // Change the interval and every film stops matching, which is exactly
        // when they all have to be made again.
        let (database, library_id, root_id) = library().await;
        let source_id =
            a_described_film(&database, library_id, root_id, "Quiet.Harbour.2019.mkv").await;
        database
            .store_thumbnails(source_id, &made(720))
            .await
            .expect("kept");

        let closer = Layout {
            every: Millis::new(5_000),
            ..every_ten_seconds()
        };
        assert_eq!(
            database
                .sources_without_thumbnails(library_id, closer, 10)
                .await
                .expect("read"),
            vec![source_id]
        );
        assert_eq!(
            database
                .count_made_thumbnails(library_id, closer)
                .await
                .expect("read"),
            0,
            "none of them were made to this shape"
        );

        let wider = Layout {
            columns: 5,
            ..every_ten_seconds()
        };
        assert_eq!(
            database
                .sources_without_thumbnails(library_id, wider, 10)
                .await
                .expect("read"),
            vec![source_id]
        );
    }

    #[tokio::test]
    async fn thumbnails_stay_inside_the_library_being_scanned() {
        let (database, films, films_root) = library().await;
        let series = database
            .create_library(
                "Series",
                LibraryKind::Series,
                "fr",
                &[("disk-two".to_string(), PathBuf::from("/mnt/two/Series"))],
            )
            .await
            .expect("library created");
        let in_films =
            a_described_film(&database, films, films_root, "Quiet.Harbour.2019.mkv").await;
        let in_series = a_described_film(
            &database,
            series.id,
            series.roots[0].id,
            "Amber.Field.S01E01.mkv",
        )
        .await;

        assert_eq!(
            database
                .sources_without_thumbnails(films, every_ten_seconds(), 10)
                .await
                .expect("read"),
            vec![in_films]
        );

        database
            .store_thumbnails(in_series, &made(720))
            .await
            .expect("kept");
        assert_eq!(
            database
                .count_made_thumbnails(films, every_ten_seconds())
                .await
                .expect("read"),
            0,
            "a film of another library counts for nothing here"
        );
    }

    #[tokio::test]
    async fn a_file_that_changed_underneath_loses_what_was_read_out_of_it() {
        // Both were read out of the copy that is gone. Left behind, they would
        // cut a film at positions belonging to another one and show a viewer
        // pictures of it.
        let (database, library_id, root_id) = library().await;
        let source_id =
            a_described_film(&database, library_id, root_id, "Quiet.Harbour.2019.mkv").await;
        database
            .store_key_frames(source_id, &[Millis::ZERO, Millis::new(4_004)])
            .await
            .expect("kept");
        database
            .store_thumbnails(source_id, &made(720))
            .await
            .expect("kept");

        database
            .refresh_source_identity(source_id, 12_345, now())
            .await
            .expect("the file changed on disk");

        assert_eq!(database.key_frames_of(source_id).await.expect("read"), None);
        assert_eq!(database.thumbnails_of(source_id).await.expect("read"), None);
    }

    #[tokio::test]
    async fn a_film_with_nowhere_to_start_is_written_down_as_having_nowhere() {
        // A reading that finished and gave nothing is an answer about the
        // file. Written down, the film is never read through again for the
        // same nothing; left out, it costs a whole reading at every scan.
        let (database, library_id, root_id) = library().await;
        let source_id =
            a_described_film(&database, library_id, root_id, "Quiet.Harbour.2019.mkv").await;

        read_through(&database, source_id, &[]).await;
        assert_eq!(
            database.key_frames_of(source_id).await.expect("read"),
            Some(Vec::new()),
            "read back as nowhere rather than as never read"
        );
        assert!(
            database
                .sources_without_key_frames(library_id, 10)
                .await
                .expect("read")
                .is_empty(),
            "and never offered up again"
        );
    }

    #[tokio::test]
    async fn a_film_nobody_has_read_for_its_key_frames_is_offered_up_once() {
        // Reading one means reading the whole file through, so this is a
        // background pass that picks up where it left off rather than one that
        // runs to the end in a single sitting.
        let (database, library_id, root_id) = library().await;
        let (_, source_id) =
            work_with_source(&database, library_id, root_id, "Quiet.Harbour.2019.mkv").await;

        assert!(
            database
                .sources_without_key_frames(library_id, 10)
                .await
                .expect("read")
                .is_empty(),
            "nothing has described this file yet, so there is nothing to read it for"
        );

        database
            .store_analysis(
                source_id,
                &SourceAnalysis {
                    container: Some("matroska,webm".to_string()),
                    duration: Some(Millis::new(7_200_000)),
                    overall_bitrate: None,
                },
                &[],
                &[],
            )
            .await
            .expect("analysis stored");
        assert_eq!(
            database
                .sources_without_key_frames(library_id, 10)
                .await
                .expect("read"),
            vec![source_id]
        );

        database
            .store_key_frames(source_id, &[Millis::ZERO])
            .await
            .expect("kept");
        assert_eq!(
            database
                .sources_without_key_frames(library_id, 10)
                .await
                .expect("read"),
            vec![source_id],
            "where it ends is still to be read"
        );
        database
            .store_where_the_film_ends(source_id, None)
            .await
            .expect("kept");
        assert!(
            database
                .sources_without_key_frames(library_id, 10)
                .await
                .expect("read")
                .is_empty(),
            "read once is read"
        );

        // A file off the disk is not a file to read.
        database
            .store_analysis(
                source_id,
                &SourceAnalysis {
                    container: Some("matroska,webm".to_string()),
                    duration: Some(Millis::new(7_200_000)),
                    overall_bitrate: None,
                },
                &[],
                &[],
            )
            .await
            .expect("analysis stored");
        database
            .mark_source_missing(source_id)
            .await
            .expect("marked");
        assert!(database
            .sources_without_key_frames(library_id, 10)
            .await
            .expect("read")
            .is_empty());
    }

    #[tokio::test]
    async fn a_film_found_to_end_early_lasts_what_it_holds_until_it_is_analysed_again() {
        let (database, library_id, root_id) = library().await;
        let source_id =
            a_described_film(&database, library_id, root_id, "Quiet.Harbour.2019.mkv").await;
        let lasts = || async {
            database
                .playable_source(source_id)
                .await
                .expect("read")
                .expect("there")
                .duration
        };
        let claimed = lasts().await;
        database
            .store_key_frames(source_id, &[Millis::ZERO, Millis::new(20_938)])
            .await
            .expect("kept");
        assert_eq!(database.count_awaiting_key_frames(library_id).await.expect("counted"), 1);
        assert_eq!(database.count_read_for_key_frames(library_id).await.expect("counted"), 0);

        database
            .store_where_the_film_ends(source_id, Some(Millis::new(21_500)))
            .await
            .expect("kept");
        assert_eq!(lasts().await, Some(Millis::new(21_500)));
        assert_eq!(database.count_awaiting_key_frames(library_id).await.expect("counted"), 0);
        assert_eq!(database.count_read_for_key_frames(library_id).await.expect("counted"), 1);

        // Analysed again, the film says what it claims once more, and where it
        // ends is read again to put it right.
        database
            .store_analysis(
                source_id,
                &SourceAnalysis {
                    container: Some("matroska,webm".to_string()),
                    duration: claimed,
                    overall_bitrate: None,
                },
                &[],
                &[],
            )
            .await
            .expect("analysis stored");
        assert_eq!(lasts().await, claimed);
        assert_eq!(
            database.sources_without_key_frames(library_id, 10).await.expect("read"),
            vec![source_id]
        );
        assert_eq!(
            database.key_frames_of(source_id).await.expect("read"),
            Some(vec![Millis::ZERO, Millis::new(20_938)]),
            "its key frames are kept"
        );
    }

    #[tokio::test]
    async fn every_matroska_film_is_read_again_for_its_key_frames_and_the_others_keep_theirs() {
        let (database, library_id, root_id) = library().await;
        let matroska =
            a_described_film(&database, library_id, root_id, "Quiet.Harbour.2019.mkv").await;
        let (_, other) =
            work_with_source(&database, library_id, root_id, "Paper.Lanterns.2021.mp4").await;
        database
            .store_analysis(
                other,
                &SourceAnalysis {
                    container: Some("mov,mp4,m4a,3gp,3g2,mj2".to_string()),
                    duration: Some(Millis::new(7_200_000)),
                    overall_bitrate: None,
                },
                &[],
                &[],
            )
            .await
            .expect("analysis stored");
        for source in [matroska, other] {
            read_through(&database, source, &[Millis::ZERO, Millis::new(20_938)]).await;
        }

        sqlx::query(include_str!("../migrations/0129_read_matroska_marks_again.sql"))
            .execute(database.writer())
            .await
            .expect("run");

        assert_eq!(database.key_frames_of(matroska).await.expect("read"), None);
        assert_eq!(
            database.sources_without_key_frames(library_id, 10).await.expect("read"),
            vec![matroska]
        );
        assert_eq!(
            database.key_frames_of(other).await.expect("read"),
            Some(vec![Millis::ZERO, Millis::new(20_938)])
        );
    }

    #[tokio::test]
    async fn reading_for_key_frames_stays_inside_the_library_being_scanned() {
        // Scanning the films must not set the tool reading through the series,
        // and the count a scan shows its progress against must not be the
        // whole server's.
        let (database, films, films_root) = library().await;
        let series = database
            .create_library(
                "Series",
                LibraryKind::Series,
                "fr",
                &[("disk-two".to_string(), PathBuf::from("/mnt/two/Series"))],
            )
            .await
            .expect("library created");
        let series_root = series.roots[0].id;

        let analysis = SourceAnalysis {
            container: Some("matroska,webm".to_string()),
            duration: Some(Millis::new(7_200_000)),
            overall_bitrate: None,
        };
        let (_, in_films) =
            work_with_source(&database, films, films_root, "Quiet.Harbour.2019.mkv").await;
        let (_, in_series) =
            work_with_source(&database, series.id, series_root, "Amber.Field.S01E01.mkv").await;
        for source in [in_films, in_series] {
            database
                .store_analysis(source, &analysis, &[], &[])
                .await
                .expect("analysis stored");
        }

        assert_eq!(
            database
                .sources_without_key_frames(films, 10)
                .await
                .expect("read"),
            vec![in_films],
            "a scan of the films reads the films and nothing else"
        );
        assert_eq!(
            database
                .count_read_for_key_frames(films)
                .await
                .expect("read"),
            0
        );

        read_through(&database, in_films, &[Millis::ZERO]).await;
        read_through(&database, in_series, &[Millis::ZERO]).await;

        assert_eq!(
            database
                .count_read_for_key_frames(films)
                .await
                .expect("read"),
            1,
            "one film read, and the episode belongs to another scan's count"
        );
        assert_eq!(
            database
                .count_read_for_key_frames(series.id)
                .await
                .expect("read"),
            1
        );
    }

    #[tokio::test]
    async fn a_photo_is_never_read_for_what_only_moving_pictures_have() {
        let (database, library_id, root_id) = library().await;
        let clip = a_described_film(&database, library_id, root_id, "clip.mp4").await;
        let photo = a_described_film(&database, library_id, root_id, "beach.jpg").await;
        sqlx::query(
            "UPDATE works SET kind = 'photo'
              WHERE id = (SELECT work_id FROM media_sources WHERE id = ?)",
        )
        .bind(photo.to_db_string())
        .execute(database.writer())
        .await
        .expect("made a photo");

        assert_eq!(
            database
                .sources_without_key_frames(library_id, 10)
                .await
                .expect("read"),
            vec![clip]
        );
        assert_eq!(
            database
                .count_awaiting_key_frames(library_id)
                .await
                .expect("read"),
            1
        );
        assert_eq!(
            database
                .sources_without_thumbnails(library_id, every_ten_seconds(), 10)
                .await
                .expect("read"),
            vec![clip]
        );
        assert_eq!(
            database
                .count_awaiting_thumbnails(library_id, every_ten_seconds())
                .await
                .expect("read"),
            1,
            "a photo has no bar to put little pictures on"
        );
    }

    #[tokio::test]
    async fn what_is_left_to_read_is_counted_rather_than_guessed_from_one_batch() {
        // The readings are done a few files at a time, so a bar sized on one
        // batch reaches its end once per batch and says nothing true about the
        // work. This is also the number the upkeep screen shows when nothing
        // is running, which is when somebody wants to know whether there is
        // anything left to do at all.
        let (database, library_id, root_id) = library().await;
        let first =
            a_described_film(&database, library_id, root_id, "Quiet.Harbour.2019.mkv").await;
        let second = a_described_film(&database, library_id, root_id, "Amber.Field.2021.mkv").await;

        assert_eq!(
            database
                .count_awaiting_key_frames(library_id)
                .await
                .expect("read"),
            2
        );
        assert_eq!(
            database
                .count_awaiting_thumbnails(library_id, every_ten_seconds())
                .await
                .expect("read"),
            2
        );

        read_through(&database, first, &[Millis::ZERO]).await;
        database
            .store_thumbnails(second, &made(720))
            .await
            .expect("kept");

        assert_eq!(
            database
                .count_awaiting_key_frames(library_id)
                .await
                .expect("read"),
            1
        );
        assert_eq!(
            database
                .count_awaiting_thumbnails(library_id, every_ten_seconds())
                .await
                .expect("read"),
            1
        );

        // A file off the disk is not a file to read, here as everywhere else.
        database.mark_source_missing(second).await.expect("marked");
        assert_eq!(
            database
                .count_awaiting_key_frames(library_id)
                .await
                .expect("read"),
            0
        );

        // Move the shape and every film is waiting again, which is exactly
        // when the number has to say so.
        let closer = Layout {
            every: Millis::new(5_000),
            ..every_ten_seconds()
        };
        assert_eq!(
            database
                .count_awaiting_thumbnails(library_id, closer)
                .await
                .expect("read"),
            1,
            "the one still on the disk, whatever was made for it in another shape"
        );
    }

    /// A subtitle track of whatever shape, for the queue that only wants one
    /// of them.
    fn subtitle_of(
        source_id: MediaSourceId,
        stream_index: i32,
        codec: &str,
        layout: SubtitleLayout,
        is_external: bool,
    ) -> Track {
        Track {
            id: TrackId::new(),
            source_id,
            stream_index,
            language: Some("fre".to_string()),
            title: None,
            is_default: false,
            is_forced: false,
            kind: TrackKind::Subtitle(SubtitleDetails {
                codec: codec.to_string(),
                layout,
                is_hearing_impaired: false,
                generated: None,
                is_external,
                external_relative_path: is_external.then(|| PathBuf::from("Quiet.Harbour.fr.srt")),
                downloaded_file: None,
            }),
        }
    }

    /// Records a film carrying exactly the subtitle tracks given.
    async fn a_film_with_subtitles(
        database: &Database,
        library_id: LibraryId,
        root_id: LibraryRootId,
        name: &str,
        tracks: impl Fn(MediaSourceId) -> Vec<Track>,
    ) -> MediaSourceId {
        let (_, source_id) = work_with_source(database, library_id, root_id, name).await;
        analysed(database, source_id, &tracks(source_id)).await;
        source_id
    }

    /// Keeps what the analyser would have read in a file.
    async fn analysed(database: &Database, source_id: MediaSourceId, tracks: &[Track]) {
        let analysis = SourceAnalysis {
            container: Some("matroska,webm".to_string()),
            duration: Some(Millis::new(7_200_000)),
            overall_bitrate: None,
        };
        database.store_analysis(source_id, &analysis, tracks, &[]).await.expect("analysis stored");
    }

    #[tokio::test]
    async fn what_is_done_and_what_is_waiting_are_counted_over_the_same_films() {
        // The two are added together to make the total of a progress bar, so
        // they have to describe the same set. A film read once and since taken
        // off the disk was counted as done and not as waiting, so the total
        // named a set neither number described, and the report subtracted one
        // from the other and could go below nought.
        let (database, library_id, root_id) = library().await;
        let here = a_described_film(&database, library_id, root_id, "Quiet.Harbour.2019.mkv").await;
        let gone =
            a_described_film(&database, library_id, root_id, "Distant.Signal.2021.mkv").await;
        for film in [here, gone] {
            read_through(&database, film, &[Millis::ZERO]).await;
        }
        assert_eq!(
            database
                .count_read_for_key_frames(library_id)
                .await
                .expect("read"),
            2
        );

        database
            .mark_source_missing(gone)
            .await
            .expect("marked absent");
        assert_eq!(
            database
                .count_read_for_key_frames(library_id)
                .await
                .expect("read"),
            1,
            "a film off the disk is not waiting, so it is not done either"
        );
        assert_eq!(
            database
                .count_awaiting_key_frames(library_id)
                .await
                .expect("read"),
            0
        );

        // And it comes back on both sides the day the disk does.
        database
            .mark_source_present(gone)
            .await
            .expect("marked present");
        assert_eq!(
            database
                .count_read_for_key_frames(library_id)
                .await
                .expect("read"),
            2
        );
    }

    #[tokio::test]
    async fn only_a_film_carrying_words_of_its_own_waits_for_them_to_be_pulled_out() {
        // Pulling the words out of a film means reading the whole file
        // through, so the queue must hold exactly the files that would give
        // something for it. Pictures are painted into the film at the moment
        // it is watched and are never pulled out; a subtitle in a file of its
        // own is already the file it would be pulled out into; and a film with
        // no subtitle at all has nothing to read for.
        let (database, library_id, root_id) = library().await;

        let carries_words = a_film_with_subtitles(
            &database,
            library_id,
            root_id,
            "Quiet.Harbour.2019.mkv",
            |source_id| {
                vec![
                    video_track(source_id),
                    subtitle_of(source_id, 2, "subrip", SubtitleLayout::Text, false),
                ]
            },
        )
        .await;
        a_film_with_subtitles(
            &database,
            library_id,
            root_id,
            "Distant.Signal.2021.mkv",
            |source_id| {
                vec![
                    video_track(source_id),
                    subtitle_of(
                        source_id,
                        2,
                        "hdmv_pgs_subtitle",
                        SubtitleLayout::Bitmap,
                        false,
                    ),
                ]
            },
        )
        .await;
        a_film_with_subtitles(
            &database,
            library_id,
            root_id,
            "Paper.Lanterns.2018.mkv",
            |source_id| {
                vec![
                    video_track(source_id),
                    subtitle_of(source_id, 2, "subrip", SubtitleLayout::Text, true),
                ]
            },
        )
        .await;
        a_described_film(&database, library_id, root_id, "Broken.Compass.2020.mkv").await;

        assert_eq!(
            database
                .sources_without_pulled_out_subtitles(library_id, 10)
                .await
                .expect("read"),
            vec![carries_words],
            "one of the four, and it is the one carrying words inside it"
        );
        assert_eq!(
            database
                .count_awaiting_pulled_out_subtitles(library_id)
                .await
                .expect("read"),
            1
        );
        assert_eq!(
            database
                .count_with_pulled_out_subtitles(library_id)
                .await
                .expect("read"),
            0
        );
    }

    #[tokio::test]
    async fn a_film_whose_words_are_pulled_out_is_never_offered_up_again() {
        // Nought is an answer here as it is everywhere else: a film whose
        // every track was already in the cache gave nothing to this reading
        // and is still done with. Left out, it would cost a whole reading at
        // every run of the upkeep, for ever.
        let (database, library_id, root_id) = library().await;
        let source_id = a_film_with_subtitles(
            &database,
            library_id,
            root_id,
            "Quiet.Harbour.2019.mkv",
            |source_id| {
                vec![
                    video_track(source_id),
                    subtitle_of(source_id, 2, "subrip", SubtitleLayout::Text, false),
                ]
            },
        )
        .await;

        database
            .store_pulled_out_subtitles(source_id, 0)
            .await
            .expect("kept");
        assert!(
            database
                .sources_without_pulled_out_subtitles(library_id, 10)
                .await
                .expect("read")
                .is_empty(),
            "read once is read, whatever the reading gave"
        );
        assert_eq!(
            database
                .count_awaiting_pulled_out_subtitles(library_id)
                .await
                .expect("read"),
            0
        );
        assert_eq!(
            database
                .count_with_pulled_out_subtitles(library_id)
                .await
                .expect("read"),
            1
        );

        // Read again is read again: one answer per file, never two.
        database
            .store_pulled_out_subtitles(source_id, 3)
            .await
            .expect("kept");
        assert_eq!(
            database
                .count_with_pulled_out_subtitles(library_id)
                .await
                .expect("read"),
            1
        );

        // Emptying the cache puts the film back in the queue. A row left
        // behind would say it is done when its words are nowhere any more.
        assert_eq!(
            database
                .forget_pulled_out_subtitles()
                .await
                .expect("forgotten"),
            1
        );
        assert_eq!(
            database
                .sources_without_pulled_out_subtitles(library_id, 10)
                .await
                .expect("read"),
            vec![source_id]
        );
    }

    #[tokio::test]
    async fn a_film_off_the_disk_or_never_described_is_not_a_film_to_pull_words_out_of() {
        let (database, library_id, root_id) = library().await;
        let (_, never_described) =
            work_with_source(&database, library_id, root_id, "Quiet.Harbour.2019.mkv").await;
        assert!(
            database
                .sources_without_pulled_out_subtitles(library_id, 10)
                .await
                .expect("read")
                .is_empty(),
            "nothing has described this file yet, so nothing knows it carries words"
        );

        let gone = a_film_with_subtitles(
            &database,
            library_id,
            root_id,
            "Distant.Signal.2021.mkv",
            |source_id| {
                vec![
                    video_track(source_id),
                    subtitle_of(source_id, 2, "subrip", SubtitleLayout::Text, false),
                ]
            },
        )
        .await;
        database
            .mark_source_missing(gone)
            .await
            .expect("marked absent");
        assert!(
            database
                .sources_without_pulled_out_subtitles(library_id, 10)
                .await
                .expect("read")
                .is_empty(),
            "a file off the disk cannot be read"
        );
        assert_eq!(
            database
                .count_awaiting_pulled_out_subtitles(library_id)
                .await
                .expect("read"),
            0
        );

        // And it is offered again the day the disk comes back.
        database
            .mark_source_present(gone)
            .await
            .expect("marked present");
        assert_eq!(
            database
                .sources_without_pulled_out_subtitles(library_id, 10)
                .await
                .expect("read"),
            vec![gone]
        );
        assert_ne!(gone, never_described);
    }

    #[tokio::test]
    async fn one_library_s_words_are_not_counted_against_another_s() {
        let (database, films, films_root) = library().await;
        let series = database
            .create_library(
                "Series",
                LibraryKind::Series,
                "fr",
                &[("disk-two".to_string(), PathBuf::from("/mnt/two/Series"))],
            )
            .await
            .expect("library created");

        let carries = |source_id: MediaSourceId| {
            vec![
                video_track(source_id),
                subtitle_of(source_id, 2, "subrip", SubtitleLayout::Text, false),
            ]
        };
        let in_films = a_film_with_subtitles(
            &database,
            films,
            films_root,
            "Quiet.Harbour.2019.mkv",
            carries,
        )
        .await;
        a_film_with_subtitles(
            &database,
            series.id,
            series.roots[0].id,
            "Distant.Signal.S01E01.mkv",
            carries,
        )
        .await;

        assert_eq!(
            database
                .sources_without_pulled_out_subtitles(films, 10)
                .await
                .expect("read"),
            vec![in_films]
        );
        database
            .store_pulled_out_subtitles(in_films, 2)
            .await
            .expect("kept");
        assert_eq!(
            database
                .count_with_pulled_out_subtitles(films)
                .await
                .expect("read"),
            1
        );
        assert_eq!(
            database
                .count_with_pulled_out_subtitles(series.id)
                .await
                .expect("read"),
            0
        );
        assert_eq!(
            database
                .count_awaiting_pulled_out_subtitles(series.id)
                .await
                .expect("read"),
            1
        );
    }

    #[test]
    fn a_position_nobody_can_read_is_left_out_rather_than_guessed_at() {
        // A boundary invented here is a segment beginning where there is no
        // picture, which is worse than a boundary missing.
        assert_eq!(
            read_positions("0,4004,,rubbish,8008"),
            vec![Millis::new(0), Millis::new(4004), Millis::new(8008)]
        );
        assert_eq!(read_positions(""), Vec::<Millis>::new());
        assert_eq!(
            write_positions(&[Millis::new(0), Millis::new(4004)]),
            "0,4004"
        );
        assert_eq!(write_positions(&[]), "");
    }
    /// A track of sound, for the queue that only wants films with a voice.
    fn a_sound_track(source_id: MediaSourceId) -> Track {
        Track {
            id: TrackId::new(),
            source_id,
            stream_index: 1,
            language: None,
            title: None,
            is_default: true,
            is_forced: false,
            kind: TrackKind::Audio(melyxar_core::media::AudioDetails {
                codec: "aac".to_string(),
                profile: None,
                channels: 2,
                channel_layout: Some("stereo".to_string()),
                sample_rate: Some(48_000),
                bit_depth: None,
                bitrate: Some(128_000),
                loudness: Default::default(),
            }),
        }
    }

    #[tokio::test]
    async fn only_a_video_with_a_voice_and_no_words_is_waiting_to_be_listened_to() {
        let (database, library_id, root_id) = library().await;
        let plain = a_film_with_subtitles(&database, library_id, root_id, "Bare.Clip.mkv", |id| {
            vec![video_track(id), a_sound_track(id)]
        })
        .await;
        // Already has words: inside, beside it, or as pictures, whatever the
        // shape, there is nothing to add.
        for (name, layout, external) in [
            ("Inside.Clip.mkv", SubtitleLayout::Text, false),
            ("Beside.Clip.mkv", SubtitleLayout::Text, true),
            ("Painted.Clip.mkv", SubtitleLayout::Bitmap, false),
        ] {
            a_film_with_subtitles(&database, library_id, root_id, name, |id| {
                vec![
                    video_track(id),
                    a_sound_track(id),
                    subtitle_of(id, 2, "subrip", layout, external),
                ]
            })
            .await;
        }
        // No sound to listen to, and no picture to be a video of.
        a_film_with_subtitles(&database, library_id, root_id, "Silent.Clip.mkv", |id| {
            vec![video_track(id)]
        })
        .await;
        a_film_with_subtitles(&database, library_id, root_id, "Song.Only.mka", |id| {
            vec![a_sound_track(id)]
        })
        .await;
        // Not read yet by the analyser, so nobody knows what it holds.
        work_with_source(&database, library_id, root_id, "Unread.Clip.mkv").await;

        // Words the server wrote itself say nothing of what somebody wrote.
        let doubtful = a_film_with_subtitles(&database, library_id, root_id, "Heard.Before.mkv", |id| {
            vec![video_track(id), a_sound_track(id), heard_subtitle(id, "eng", "before.srt")]
        })
        .await;

        assert_eq!(
            database.sources_awaiting_listening(library_id, &by("heavy", &["heavy"])).await.expect("read"),
            vec![plain, doubtful]
        );
        assert_eq!(database.count_awaiting_listening(library_id, &by("heavy", &["heavy"])).await.expect("read"), 2);
    }

    /// The listening a video is to have, by this model or by one as good.
    fn by(model: &'static str, good_enough: &[&'static str]) -> WantedListening {
        WantedListening { by: model, good_enough: good_enough.to_vec() }
    }

    /// A library of two videos with a voice, and what waits in it.
    async fn two_videos() -> (Database, LibraryId, MediaSourceId, MediaSourceId) {
        let (database, library_id, root_id) = library().await;
        let mut sources = Vec::new();
        for name in ["Talk.mkv", "Wind.mkv"] {
            let source = a_film_with_subtitles(&database, library_id, root_id, name, |id| {
                vec![video_track(id), a_sound_track(id)]
            });
            sources.push(source.await);
        }
        (database, library_id, sources[0], sources[1])
    }

    #[tokio::test]
    async fn a_file_listened_to_is_done_even_when_nothing_was_heard() {
        let (database, library_id, talk, wind) = two_videos().await;
        let light = by("light", &["light", "heavy"]);
        assert_eq!(database.count_awaiting_listening(library_id, &light).await.expect("read"), 2);

        let heard = heard_subtitle(talk, "eng", "talk.srt");
        assert!(database.store_listening(talk, "light", 42, Some(&heard)).await.expect("kept").is_empty());
        database.store_listening(wind, "light", 0, None).await.expect("kept");

        assert_eq!(database.count_awaiting_listening(library_id, &light).await.expect("read"), 0);
        assert!(database.sources_awaiting_listening(library_id, &light).await.expect("read").is_empty());
        assert_eq!(database.count_listened_to(library_id, &light).await.expect("read"), 2);
        assert_eq!(database.lines_heard_in(talk, &light).await.expect("read"), Some(42));
        assert_eq!(database.lines_heard_in(wind, &light).await.expect("read"), Some(0), "nothing said is an answer");

        // A better model chosen, both wait again, and what is there stays there
        // until then.
        let heavy = by("heavy", &["heavy"]);
        assert_eq!(database.sources_awaiting_listening(library_id, &heavy).await.expect("read"), vec![talk, wind]);
        assert_eq!(database.count_listened_to(library_id, &heavy).await.expect("read"), 0);
        assert_eq!(database.lines_heard_in(talk, &heavy).await.expect("read"), None, "not by one good enough");
        assert_eq!(database.tracks_of_source(talk).await.expect("read").len(), 3);

        // A file off the disk is neither waiting nor done.
        database.mark_source_missing(wind).await.expect("marked");
        assert_eq!(database.count_listened_to(library_id, &light).await.expect("read"), 1);
        assert_eq!(database.count_awaiting_listening(library_id, &heavy).await.expect("read"), 1);
    }

    #[tokio::test]
    async fn a_new_listening_takes_the_place_of_the_old_one_and_of_its_translation() {
        let (database, library_id, talk, _) = two_videos().await;
        let first = heard_subtitle(talk, "eng", "first.srt");
        let french = written_subtitle(talk, Generated::Translated, "fre", "french.srt");
        database.store_listening(talk, "light", 12, Some(&first)).await.expect("kept");
        database.store_translation(talk, "fre", "light", Some(&french)).await.expect("kept");
        assert_eq!(database.count_awaiting_translation(library_id, &into_french(&["light"])).await.expect("read"), 0);

        let second = heard_subtitle(talk, "eng", "second.srt");
        let mut taken = database.store_listening(talk, "heavy", 14, Some(&second)).await.expect("kept");
        taken.sort_by(|a, b| a.1.cmp(&b.1));
        assert_eq!(taken, vec![(first.id, "first.srt".to_string()), (french.id, "french.srt".to_string())]);
        let left: Vec<TrackId> = database
            .tracks_of_source(talk)
            .await
            .expect("read")
            .into_iter()
            .filter(|track| matches!(track.kind, TrackKind::Subtitle(_)))
            .map(|track| track.id)
            .collect();
        assert_eq!(left, vec![second.id]);
        assert_eq!(
            database.subtitles_awaiting_translation(library_id, &into_french(&["light"])).await.expect("read"),
            vec![(talk, "second.srt".to_string())],
            "and what was heard anew is to be translated anew"
        );
    }

    #[tokio::test]
    async fn a_file_that_fails_time_after_time_is_left_alone_until_something_changes() {
        let (database, library_id, talk, wind) = two_videos().await;
        let light = by("light", &["light", "heavy"]);
        for _ in 0..2 {
            database.note_failed_listening(talk, "light").await.expect("kept");
        }
        assert_eq!(database.count_awaiting_listening(library_id, &light).await.expect("read"), 2, "it may work yet");
        database.note_failed_listening(talk, "light").await.expect("kept");
        assert_eq!(database.sources_awaiting_listening(library_id, &light).await.expect("read"), vec![wind]);

        // Another model starts afresh, and so does this one after it.
        let heavy = by("heavy", &["heavy"]);
        assert_eq!(database.count_awaiting_listening(library_id, &heavy).await.expect("read"), 2);
        database.note_failed_listening(talk, "heavy").await.expect("kept");
        assert_eq!(database.count_awaiting_listening(library_id, &light).await.expect("read"), 2);

        // Asked for by hand, or a file that is not the same any more.
        for _ in 0..3 {
            database.note_failed_listening(talk, "light").await.expect("kept");
        }
        assert_eq!(database.count_awaiting_listening(library_id, &light).await.expect("read"), 1);
        database.forget_listening(talk).await.expect("forgotten");
        assert_eq!(database.count_awaiting_listening(library_id, &light).await.expect("read"), 2);
    }

    #[tokio::test]
    async fn a_file_that_changed_is_listened_to_again_and_keeps_its_words_until_then() {
        let (database, library_id, talk, wind) = two_videos().await;
        let light = by("light", &["light"]);
        for source in [talk, wind] {
            let heard = heard_subtitle(source, "eng", &format!("{source}.srt"));
            database.store_listening(source, "light", 12, Some(&heard)).await.expect("kept");
        }
        for _ in 0..3 {
            database.note_failed_listening(talk, "light").await.expect("kept");
        }
        database.refresh_source_identity(talk, 4_096, now()).await.expect("changed");
        let subtitles = database.tracks_of_source(talk).await.expect("read");
        assert_eq!(subtitles.len(), 1, "the words heard are all that is left of the old copy: {subtitles:?}");

        // Read again by the analyser, as a file that changed is.
        analysed(&database, talk, &[video_track(talk), a_sound_track(talk)]).await;
        assert_eq!(database.sources_awaiting_listening(library_id, &light).await.expect("read"), vec![talk]);
    }

    /// A subtitle the server wrote itself, heard or translated, in a file of
    /// its own.
    fn written_subtitle(source_id: MediaSourceId, how: Generated, language: &str, file: &str) -> Track {
        Track {
            language: Some(language.to_string()),
            kind: TrackKind::Subtitle(SubtitleDetails {
                generated: Some(how),
                is_external: true,
                downloaded_file: Some(file.to_string()),
                ..match subtitle_of(source_id, 0, "subrip", SubtitleLayout::Text, false).kind {
                    TrackKind::Subtitle(details) => details,
                    _ => unreachable!("a subtitle"),
                }
            }),
            ..subtitle_of(source_id, 0, "subrip", SubtitleLayout::Text, false)
        }
    }

    fn heard_subtitle(source_id: MediaSourceId, language: &str, file: &str) -> Track {
        written_subtitle(source_id, Generated::Heard, language, file)
    }

    fn into_french(good_enough: &[&'static str]) -> WantedTranslation {
        WantedTranslation { language: "fre".to_string(), good_enough: good_enough.to_vec() }
    }

    #[tokio::test]
    async fn a_subtitle_that_listening_wrote_waits_to_be_translated_whatever_was_spoken() {
        let (database, library_id, root_id) = library().await;
        let mut sources = Vec::new();
        for name in ["English.mkv", "Spanish.mkv", "French.mkv", "Silent.mkv", "Written.mkv", "Gone.mkv"] {
            let source = a_film_with_subtitles(&database, library_id, root_id, name, |id| {
                vec![video_track(id), a_sound_track(id)]
            })
            .await;
            sources.push(source);
        }
        let [english, spanish, french, silent, written, gone] = sources[..] else { unreachable!() };

        for (source, language, file) in
            [(english, "eng", "english.srt"), (spanish, "spa", "spanish.srt"), (french, "fre", "french.srt"), (gone, "eng", "gone.srt")]
        {
            database.store_listening(source, "light", 12, Some(&heard_subtitle(source, language, file))).await.expect("kept");
        }
        database.store_listening(silent, "light", 0, None).await.expect("kept");
        // An English subtitle somebody wrote, not one that was heard.
        database
            .add_downloaded_subtitle(
                written,
                &Track { language: Some("eng".to_string()), ..subtitle_of(written, 0, "subrip", SubtitleLayout::Text, false) },
            )
            .await
            .expect("added");
        database.mark_source_missing(gone).await.expect("marked");

        let wanted = into_french(&["light", "heavy"]);
        assert_eq!(
            database.subtitles_awaiting_translation(library_id, &wanted).await.expect("read"),
            vec![(english, "english.srt".to_string()), (spanish, "spanish.srt".to_string())],
            "not the one already in French"
        );
        assert_eq!(database.count_awaiting_translation(library_id, &wanted).await.expect("read"), 2);
        for (source, file) in [(english, Some("english.srt")), (french, None), (silent, None), (gone, None)] {
            assert_eq!(
                database.subtitle_awaiting_translation(source, &wanted).await.expect("read").as_deref(),
                file,
                "one video alone answers as it does among the others"
            );
        }

        database.store_translation(english, "fre", "light", None).await.expect("kept");
        database.store_translation(spanish, "fre", "heavy", None).await.expect("kept");
        assert_eq!(database.count_awaiting_translation(library_id, &wanted).await.expect("read"), 0);
        assert_eq!(
            database.subtitles_awaiting_translation(library_id, &into_french(&["heavy"])).await.expect("read"),
            vec![(english, "english.srt".to_string())],
            "a better model chosen, what the lighter one made waits again"
        );
        let into_german = WantedTranslation { language: "ger".to_string(), good_enough: vec!["light", "heavy"] };
        assert_eq!(
            database.count_awaiting_translation(library_id, &into_german).await.expect("read"),
            3,
            "and another language makes all of them wait again"
        );
    }

    #[tokio::test]
    async fn a_new_translation_takes_the_place_of_the_old_one_and_leaves_what_was_heard() {
        let (database, library_id, root_id) = library().await;
        let source = a_film_with_subtitles(&database, library_id, root_id, "Heard.mkv", |id| {
            vec![video_track(id), a_sound_track(id)]
        })
        .await;
        let english = heard_subtitle(source, "eng", "english.srt");
        database.store_listening(source, "light", 12, Some(&english)).await.expect("kept");

        let first = written_subtitle(source, Generated::Translated, "fre", "first.srt");
        let second = written_subtitle(source, Generated::Translated, "ger", "second.srt");
        assert!(database.store_translation(source, "fre", "light", Some(&first)).await.expect("kept").is_empty());
        assert_eq!(
            database.store_translation(source, "ger", "light", Some(&second)).await.expect("kept"),
            vec![(first.id, "first.srt".to_string())]
        );
        let subtitles: Vec<(TrackId, Option<Generated>)> = database
            .tracks_of_source(source)
            .await
            .expect("read")
            .into_iter()
            .filter_map(|track| match track.kind {
                TrackKind::Subtitle(details) => Some((track.id, details.generated)),
                _ => None,
            })
            .collect();
        assert_eq!(subtitles.len(), 2);
        assert!(subtitles.contains(&(english.id, Some(Generated::Heard))));
        assert!(subtitles.contains(&(second.id, Some(Generated::Translated))));
    }

    #[tokio::test]
    async fn forgetting_a_listening_takes_its_subtitles_and_puts_the_file_back_in_the_queue() {
        let (database, library_id, root_id) = library().await;
        let source = a_film_with_subtitles(&database, library_id, root_id, "Heard.mkv", |id| {
            vec![video_track(id), a_sound_track(id)]
        })
        .await;
        let other = a_film_with_subtitles(&database, library_id, root_id, "Other.mkv", |id| {
            vec![video_track(id), a_sound_track(id)]
        })
        .await;
        let english = heard_subtitle(source, "eng", "english.srt");
        let french = written_subtitle(source, Generated::Translated, "fre", "french.srt");
        database.store_listening(source, "light", 12, Some(&english)).await.expect("kept");
        database.store_translation(source, "fre", "light", Some(&french)).await.expect("kept");
        database.store_listening(other, "light", 3, Some(&heard_subtitle(other, "eng", "other.srt"))).await.expect("kept");
        let light = by("light", &["light"]);
        assert_eq!(database.count_awaiting_listening(library_id, &light).await.expect("read"), 0);

        let mut taken = database.forget_listening(source).await.expect("forgotten");
        taken.sort_by(|a, b| a.1.cmp(&b.1));
        assert_eq!(taken, vec![(english.id, "english.srt".to_string()), (french.id, "french.srt".to_string())]);

        assert!(database.tracks_of_source(source).await.expect("read").iter().all(|track| track.id != english.id && track.id != french.id));
        assert_eq!(
            database.sources_awaiting_listening(library_id, &light).await.expect("read").len(),
            1,
            "the file is waiting to be listened to again"
        );
        assert_eq!(
            database.count_awaiting_translation(library_id, &into_french(&["light"])).await.expect("read"),
            1,
            "and what was done to another file is left alone"
        );
        assert!(database.forget_listening(source).await.expect("forgotten").is_empty(), "nothing is left to take");
    }
}
