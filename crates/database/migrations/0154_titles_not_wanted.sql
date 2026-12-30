-- The titles an account asked not to be offered again on the page of
-- requests, named by the provider's catalogue and identifier: they are not
-- on the server, so there is no work to point at.
CREATE TABLE title_dismissals (
    user_id    TEXT NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    -- films or series.
    catalogue  TEXT NOT NULL,
    tmdb_id    TEXT NOT NULL,
    created_at TEXT NOT NULL,
    PRIMARY KEY (user_id, catalogue, tmdb_id)
) STRICT;
