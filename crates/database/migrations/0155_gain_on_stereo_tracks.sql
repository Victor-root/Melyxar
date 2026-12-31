-- Whether the gain each account set after the fold also lifts the tracks that
-- were already stereo. Not until somebody asks: lifting one means converting a
-- sound that would otherwise be handed over as it is.
ALTER TABLE user_preferences ADD COLUMN downmix_gain_on_stereo INTEGER NOT NULL DEFAULT 0;
