-- How bright a film of wide gamut colour comes out where it is converted to
-- standard range: at the level the standards aim at, or lifted one or two
-- steps further in the dark and middle tones. The first is what every account
-- starts on.
ALTER TABLE user_preferences ADD COLUMN wide_gamut_brightness TEXT NOT NULL DEFAULT 'standard';
