-- Whether an AV1 film is stored without its grain and asks the player to lay
-- some over it, which is grain that can be left out without converting
-- anything. Empty for every other codec, and for a film nobody asked yet.
ALTER TABLE tracks ADD COLUMN asks_for_grain INTEGER;
