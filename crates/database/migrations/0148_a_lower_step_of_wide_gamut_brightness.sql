-- A step is added below the others and every name moves up one: the lowest
-- is now called low, and standard is what bright was. A step somebody chose
-- keeps the same picture under its new name. One never chosen stays standard
-- and comes out a step brighter, which is the point.
UPDATE user_preferences
   SET wide_gamut_brightness = CASE wide_gamut_brightness
                                   WHEN 'bright' THEN 'standard'
                                   WHEN 'brighter' THEN 'bright'
                                   ELSE wide_gamut_brightness
                               END;
