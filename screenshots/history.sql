-- Run by capture.ts once the first check of the Madeira trip (id 1) has
-- found prices from the fake price source. The page's clock is fixed at the
-- start of the run (@now, set by the caller) while the server's runs on, so
-- this moves that check to just before the page's clock, and adds the earlier checks a
-- trip checked every 6 hours would have had, so the chart has a history,
-- and the part of two more price sources in that check (see below).
-- Mirrors the tables of server/migrations (trips, then sources).
.timeout 5000
BEGIN;

UPDATE trips
SET last_checked_at = @now - 600, next_check_at = @now - 600 + 6 * 3600
WHERE id = 1;

UPDATE price_history SET checked_at = @now - 600 WHERE trip_id = 1;

-- Options are kept up to 48 hours after a check last saw them.
UPDATE trip_options
SET observed_at = @now - 600
  - (CAST(substr(departure_date, 9) AS INTEGER) % 4) * 9 * 3600
WHERE trip_id = 1;

-- Hours before the first check, and the best price then in cents above it.
WITH earlier (hours, above) AS (
  VALUES (6, 0), (12, 1200), (18, 1200), (24, 2600), (30, 2600),
    (36, 2600), (42, 1900), (48, 3400), (54, 3400), (60, 4100),
    (66, 4100), (72, 4100), (78, 5200), (84, 4400), (90, 4400),
    (96, 6100)
)
INSERT INTO price_history (trip_id, user_id, checked_at, price_minor, currency)
SELECT trip_id, user_id, checked_at - hours * 3600, price_minor + above, currency
FROM price_history, earlier
WHERE trip_id = 1;

-- The job can point only Travelpayouts at a fake (the server has no base
-- URL setting for Ryanair or SerpApi), so the other two sources' part of
-- the check is written here, as the checker writes it: Ryanair answered
-- with one option, a paired round trip a little dearer than the best and
-- on another route, and SerpApi was skipped, its month used up. Sources
-- without a quota are asked first, freshest first.
INSERT INTO trip_options (trip_id, user_id, origin, destination, departure_date,
  return_date, price_minor, currency, airline, flight_number, stops_out, stops_back,
  duration_out_minutes, duration_back_minutes, source, booking_url, observed_at,
  expires_at)
SELECT trip_id, user_id, CASE origin WHEN 'BGY' THEN 'MXP' ELSE 'BGY' END,
  destination, departure_date, return_date, price_minor + 700, currency, 'FR', NULL,
  0, 0, NULL, NULL, 'ryanair', 'https://www.ryanair.com/', @now - 600,
  @now - 600 + 24 * 3600
FROM trip_options
WHERE trip_id = 1
ORDER BY price_minor, origin, departure_date
LIMIT 1;

UPDATE trip_sources SET position = 1 WHERE trip_id = 1 AND source = 'travelpayouts';

INSERT INTO trip_sources (trip_id, user_id, source, position, outcome, skipped, prices,
  tried_at)
SELECT id, user_id, 'ryanair', 0, 'answered', NULL, 1, @now - 600 FROM trips WHERE id = 1
UNION ALL
SELECT id, user_id, 'serpapi', 2, 'skipped', 'monthly_cap', 0, NULL FROM trips WHERE id = 1;

COMMIT;
