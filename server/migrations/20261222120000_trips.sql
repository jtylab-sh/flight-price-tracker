-- Trips to watch; round trips only for now. Airports are IATA codes joined by
-- commas. Dates are calendar dates (YYYY-MM-DD) with no time zone; times are
-- Unix seconds.
CREATE TABLE trips (
    id INTEGER PRIMARY KEY,
    user_id INTEGER NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    name TEXT,
    trip_type TEXT NOT NULL CHECK (trip_type = 'round_trip'),
    origins TEXT NOT NULL,
    destinations TEXT NOT NULL,
    earliest_departure TEXT NOT NULL,
    latest_return TEXT NOT NULL,
    min_stay_days INTEGER NOT NULL,
    max_stay_days INTEGER NOT NULL,
    currency TEXT NOT NULL,
    -- NULL: the server's CHECK_INTERVAL_MINUTES.
    check_interval_minutes INTEGER,
    paused BOOLEAN NOT NULL DEFAULT FALSE,
    -- Bumped when what the trip searches changes, so a check that started
    -- before the change is not saved.
    search_revision INTEGER NOT NULL DEFAULT 0,
    next_check_at INTEGER NOT NULL DEFAULT (unixepoch()),
    -- When the last check ended, and why it failed (NULL when it worked).
    last_checked_at INTEGER,
    last_error TEXT,
    -- Failed checks in a row, for the backoff.
    failures INTEGER NOT NULL DEFAULT 0,
    -- The lowest price any check found since the search last changed, in
    -- minor units: what alerts compare with. History is pruned, this is not.
    lowest_price INTEGER,
    created_at INTEGER NOT NULL DEFAULT (unixepoch())
);

CREATE INDEX trips_user_id ON trips (user_id);
CREATE INDEX trips_due ON trips (next_check_at) WHERE NOT paused;

-- The cheapest options known, at most CHEAPEST_OPTIONS per trip, one per
-- route and departure day (sources answer with the cheapest per day). Each
-- check replaces the days it saw and adds new ones; one not seen again for
-- 48 hours (observed_at), or that has left, is dropped. Prices are in minor
-- units.
CREATE TABLE trip_options (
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
    PRIMARY KEY (trip_id, origin, destination, departure_date)
) WITHOUT ROWID;

CREATE INDEX trip_options_user_id ON trip_options (user_id);

-- The best option after each successful check that left one.
CREATE TABLE price_history (
    id INTEGER PRIMARY KEY,
    trip_id INTEGER NOT NULL REFERENCES trips (id) ON DELETE CASCADE,
    user_id INTEGER NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    checked_at INTEGER NOT NULL,
    price_minor INTEGER NOT NULL,
    currency TEXT NOT NULL
);

CREATE INDEX price_history_trip ON price_history (trip_id, checked_at);
CREATE INDEX price_history_user_id ON price_history (user_id);

-- Answers of price sources by request, shared by every trip that asks the
-- same thing. Public prices, not user data.
CREATE TABLE price_cache (
    cache_key TEXT PRIMARY KEY,
    fetched_at INTEGER NOT NULL,
    quotes TEXT NOT NULL
) WITHOUT ROWID;

-- Checks out of schedule a user asked for (Check now, a new trip, a changed
-- search), to cap them per hour. Rows older than an hour are deleted.
CREATE TABLE immediate_checks (
    user_id INTEGER NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    requested_at INTEGER NOT NULL
);

CREATE INDEX immediate_checks_user ON immediate_checks (user_id, requested_at);
