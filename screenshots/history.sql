-- Run by capture.ts once the first check of a trip it added (@trip) is
-- done, with or without prices from the fake price sources. The page's
-- clock is fixed at the start of the run (@now, set by the caller) while
-- the server's runs on, so this moves that check to just before the page's
-- clock, and adds the earlier checks a trip checked every 6 hours would
-- have had, so the chart has a history (none for a trip without a price).
-- What each source did is the server's own record. Mirrors the tables of
-- server/migrations/0001_schema.sql.
.timeout 5000
BEGIN;

UPDATE trips
SET last_checked_at = @now - 600, next_check_at = @now - 600 + 6 * 3600
WHERE id = @trip;

UPDATE price_history SET checked_at = @now - 600 WHERE trip_id = @trip;

-- Travelpayouts repeats prices travellers found in the last 48 hours, so
-- its options were seen at different times; the others were just asked.
UPDATE trip_options
SET observed_at = @now - 600 - CASE source WHEN 'travelpayouts'
  THEN (CAST(substr(departure_date, 9) AS INTEGER) % 4) * 9 * 3600 ELSE 0 END
WHERE trip_id = @trip;

UPDATE trip_sources SET tried_at = @now - 600
WHERE trip_id = @trip AND tried_at IS NOT NULL;

-- Hours before the first check, and the best price then in percent above
-- it (about 12 EUR above a 100 EUR trip, 3 above a 26 EUR one-way).
WITH earlier (hours, above) AS (
  VALUES (6, 0), (12, 12), (18, 12), (24, 26), (30, 26),
    (36, 26), (42, 19), (48, 34), (54, 34), (60, 41),
    (66, 41), (72, 41), (78, 52), (84, 44), (90, 44),
    (96, 61)
)
INSERT INTO price_history (trip_id, user_id, checked_at, price_minor, currency)
SELECT trip_id, user_id, checked_at - hours * 3600,
  price_minor + price_minor * above / 100, currency
FROM price_history, earlier
WHERE trip_id = @trip;

COMMIT;
