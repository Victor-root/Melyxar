-- Videos are listened to by other models than those there were, chosen anew:
-- none of the old ones is offered any more.
UPDATE server_settings SET speech_model = NULL;

-- Which model listened to a file. Nothing for one of those there were before,
-- or for a file that changed since: it waits to be listened to again, and
-- keeps the subtitle it has until then.
ALTER TABLE media_source_speech ADD COLUMN heard_by TEXT;

-- The files that could not be listened to, by which model and how many times:
-- one that fails every night is given up on, or it would take hours of every
-- night for nothing. Another model starts afresh.
CREATE TABLE media_source_speech_failures (
    source_id TEXT PRIMARY KEY REFERENCES media_sources (id) ON DELETE CASCADE,
    tried_by  TEXT NOT NULL,
    times     INTEGER NOT NULL
);
