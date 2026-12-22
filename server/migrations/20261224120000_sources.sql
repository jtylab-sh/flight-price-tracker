-- More than one price source: a trip may choose its sources and their
-- order, each source keeps its own options, and the calls to each source
-- are counted for its caps.

-- The trip's sources in its order, names joined by commas; NULL for the
-- server's default (every configured source, freshest first). Not part of
-- the search: changing it keeps the trip's prices, history and alerts.
ALTER TABLE trips ADD COLUMN sources TEXT;

-- Options per source: the same route and day can have one from each, and
-- the trip shows the cheapest (the fresher source at the same price).
-- expires_at: until when an option is kept without its source offering it
-- again, the observation plus the source's staleness age (Unix seconds).
CREATE TABLE trip_options_by_source (
    trip_id INTEGER NOT NULL REFERENCES trips (id) ON DELETE CASCADE,
    user_id INTEGER NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    origin TEXT NOT NULL,
    destination TEXT NOT NULL,
    departure_date TEXT NOT NULL,
    return_date TEXT NOT NULL,
    price_minor INTEGER NOT NULL,
    currency TEXT NOT NULL,
    airline TEXT,
    flight_number TEXT,
    stops_out INTEGER,
    stops_back INTEGER,
    duration_out_minutes INTEGER,
    duration_back_minutes INTEGER,
    source TEXT NOT NULL,
    booking_url TEXT,
    observed_at INTEGER NOT NULL,
    expires_at INTEGER NOT NULL,
    PRIMARY KEY (trip_id, origin, destination, departure_date, source)
) WITHOUT ROWID;

-- Every option so far is from Travelpayouts, kept 48 hours.
INSERT INTO trip_options_by_source (trip_id, user_id, origin, destination, departure_date,
    return_date, price_minor, currency, airline, flight_number, stops_out, stops_back,
    duration_out_minutes, duration_back_minutes, source, booking_url, observed_at, expires_at)
SELECT trip_id, user_id, origin, destination, departure_date, return_date, price_minor,
    currency, airline, flight_number, stops_out, stops_back, duration_out_minutes,
    duration_back_minutes, source, booking_url, observed_at, observed_at + 172800
FROM trip_options;

DROP TABLE trip_options;
ALTER TABLE trip_options_by_source RENAME TO trip_options;
CREATE INDEX trip_options_user_id ON trip_options (user_id);

-- Calls sent to each source per UTC day, retries included, counted before
-- each one is sent; the caps of a source with a quota are checked against
-- them. Only this month and the last are kept. Not user data.
CREATE TABLE source_usage (
    source TEXT NOT NULL,
    day TEXT NOT NULL,
    calls INTEGER NOT NULL,
    PRIMARY KEY (source, day)
) WITHOUT ROWID;

-- Sources held for the whole server until `until` (Unix seconds): one that
-- asked to wait, refuses us or answers in a shape we cannot read. reason:
-- the failure kind. Not user data.
CREATE TABLE source_holds (
    source TEXT PRIMARY KEY,
    until INTEGER NOT NULL,
    reason TEXT NOT NULL
) WITHOUT ROWID;

-- What each source did in a trip's checks. position: its place in the last
-- check, NULL when the last check did not include it or the search changed.
-- held_until: the source's hold when the check found it held. tried_at:
-- when the source was last asked for the trip (answered or not), kept
-- across checks and edits for the per-trip interval of a source with a
-- quota.
CREATE TABLE trip_sources (
    trip_id INTEGER NOT NULL REFERENCES trips (id) ON DELETE CASCADE,
    user_id INTEGER NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    source TEXT NOT NULL,
    position INTEGER,
    outcome TEXT NOT NULL,
    skipped TEXT,
    failure TEXT,
    prices INTEGER NOT NULL DEFAULT 0,
    held_until INTEGER,
    tried_at INTEGER,
    PRIMARY KEY (trip_id, source)
) WITHOUT ROWID;

CREATE INDEX trip_sources_user_id ON trip_sources (user_id);

-- Cached answers were stored in an older shape. reuse_secs: how long the
-- answer is reused, decided when it is stored (longer for a route a source
-- does not fly).
DELETE FROM price_cache;
ALTER TABLE price_cache ADD COLUMN reuse_secs INTEGER NOT NULL DEFAULT 0;
