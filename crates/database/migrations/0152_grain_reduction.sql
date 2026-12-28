-- How much of a film's grain each account wants taken off. Nothing until
-- somebody asks: taking it off means converting films that would otherwise be
-- handed over as they are, and many like the grain a film was shot with.
ALTER TABLE user_preferences ADD COLUMN grain_reduction TEXT NOT NULL DEFAULT 'off';
