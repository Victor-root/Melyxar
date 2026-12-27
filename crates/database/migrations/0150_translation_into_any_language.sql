-- The subtitles written by listening are translated into the language the
-- administrator chooses, by a model chosen among those offered, and no longer
-- from English into French by the only one there was.
ALTER TABLE server_settings ADD COLUMN translation_model TEXT;
-- Two letters, or nothing for no translation at all.
ALTER TABLE server_settings ADD COLUMN translation_language TEXT;

-- What a subtitle was translated into, as its track says it, and by which
-- model: another language asked for, or a better model chosen, and it waits
-- again. Nothing for one that never was.
ALTER TABLE media_source_speech ADD COLUMN translated_into TEXT;
ALTER TABLE media_source_speech ADD COLUMN translated_by TEXT;

-- What was translated so far went into French, by a model no longer used: it
-- stays as it is until a model of today makes it again.
UPDATE media_source_speech SET translated_into = 'fre', translated_by = 'opus_mt' WHERE translated = 1;
UPDATE server_settings
   SET translation_language = 'fr'
 WHERE EXISTS (SELECT 1 FROM media_source_speech WHERE translated = 1);

-- One is a subtitle written from what was heard, two its translation: with one
-- number for both, only their languages told them apart.
UPDATE tracks SET is_generated = 2
 WHERE is_generated = 1 AND language = 'fre'
   AND source_id IN (SELECT source_id FROM media_source_speech WHERE translated = 1);

ALTER TABLE media_source_speech DROP COLUMN translated;

-- One code for each language, where two were kept side by side: a picker
-- showed the same language twice.
UPDATE tracks
   SET language = CASE language
        WHEN 'ar' THEN 'ara' WHEN 'cs' THEN 'cze' WHEN 'ces' THEN 'cze' WHEN 'da' THEN 'dan'
        WHEN 'el' THEN 'gre' WHEN 'ell' THEN 'gre' WHEN 'fi' THEN 'fin' WHEN 'he' THEN 'heb'
        WHEN 'hi' THEN 'hin' WHEN 'hu' THEN 'hun' WHEN 'ko' THEN 'kor' WHEN 'no' THEN 'nor'
        WHEN 'pl' THEN 'pol' WHEN 'sv' THEN 'swe' WHEN 'th' THEN 'tha' WHEN 'tr' THEN 'tur'
        WHEN 'uk' THEN 'ukr' WHEN 'vi' THEN 'vie' ELSE language END
 WHERE language IN ('ar', 'cs', 'ces', 'da', 'el', 'ell', 'fi', 'he', 'hi', 'hu', 'ko', 'no', 'pl', 'sv', 'th', 'tr', 'uk', 'vi');
UPDATE user_preferences SET preferred_audio_language = 'cze' WHERE preferred_audio_language = 'ces';
UPDATE user_preferences SET preferred_audio_language = 'gre' WHERE preferred_audio_language = 'ell';
UPDATE user_preferences SET preferred_subtitle_language = 'cze' WHERE preferred_subtitle_language = 'ces';
UPDATE user_preferences SET preferred_subtitle_language = 'gre' WHERE preferred_subtitle_language = 'ell';
