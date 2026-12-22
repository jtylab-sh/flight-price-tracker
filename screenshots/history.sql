-- Run by capture.ts once the first check of the Madeira trip (id 1) has
-- found prices from the fake price source. The page's clock is fixed at the
-- start of the run (@now, set by the caller) while the server's runs on, so
-- this moves that check to just before the page's clock, and adds the earlier checks a
-- trip checked every 6 hours would have had, so the chart has a history.
-- Mirrors the tables of server/migrations/20261222120000_trips.sql.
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

COMMIT;
