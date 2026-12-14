-- Where the custom step of brightness of converted wide gamut colour stands,
-- on a scale from 1 to 10, kept while another step is chosen. It starts one
-- point above the brightest named step.
ALTER TABLE user_preferences ADD COLUMN wide_gamut_custom_level INTEGER NOT NULL DEFAULT 6;
