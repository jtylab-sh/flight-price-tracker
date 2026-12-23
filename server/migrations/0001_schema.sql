-- The whole database. Before 1.0 there is no upgrade path: this file is
-- edited in place, and ANY edit of it, a comment or whitespace included,
-- makes existing databases refused at start (see `db.rs`): delete them and
-- run `scripts/seed.ts`.
-- Times are Unix seconds, dates are calendar dates (YYYY-MM-DD) with no
-- time zone, prices are integers in minor units plus a currency code.

-- Accounts: the first one, made at setup, is the admin; the others come
-- from invites. Usernames are unique ignoring ASCII case. AUTOINCREMENT, so
-- the id of a removed account is never given to another: log lines and
-- anything kept in memory by id always mean the same person.
CREATE TABLE users (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    username TEXT NOT NULL UNIQUE COLLATE NOCASE,
    password_hash TEXT NOT NULL,
    is_admin BOOLEAN NOT NULL DEFAULT FALSE,
    locale TEXT NOT NULL,
    created_at INTEGER NOT NULL DEFAULT (unixepoch()),
    -- The WebAuthn user handle its passkeys carry: random, so it says
    -- nothing about the account.
    passkey_handle BLOB NOT NULL UNIQUE DEFAULT (randomblob(16)),
    -- Where the account's alerts go: Apprise URLs, one per line; NULL for
    -- none. They hold tokens, so they are never logged and the API shows
    -- them masked.
    apprise_urls TEXT,
    -- IATA codes of the airlines the account never wants, sorted, joined by
    -- commas; NULL for none. Options flown by them are never saved.
    blocked_airlines TEXT,
    -- What a new trip starts with (`trips.new_low_alerts`,
    -- `trips.weekly_digest`).
    new_low_alerts BOOLEAN NOT NULL DEFAULT TRUE,
    weekly_digest BOOLEAN NOT NULL DEFAULT TRUE,
    -- The official air safety lists whose airlines the account leaves out
    -- (`safety_lists`), their keys joined by commas; NULL for none. A new
    -- account starts with every list.
    safety_lists TEXT
);

-- Signed-in browsers. Only a SHA-256 of the cookie's token is stored, so a
-- copy of the database cannot be used to sign in.
CREATE TABLE sessions (
    token_hash BLOB PRIMARY KEY,
    user_id INTEGER NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    created_at INTEGER NOT NULL DEFAULT (unixepoch()),
    expires_at INTEGER NOT NULL
) WITHOUT ROWID;

CREATE INDEX sessions_user_id ON sessions (user_id);

-- Links the admin made for one person each to create an account with, the
-- only way to make one after setup. Only a SHA-256 of the link's token is
-- stored. A row lives until its account is made (in the same transaction)
-- or the admin revokes it; past expires_at it is never accepted.
CREATE TABLE invites (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    token_hash BLOB NOT NULL UNIQUE,
    created_at INTEGER NOT NULL DEFAULT (unixepoch()),
    expires_at INTEGER NOT NULL
);

-- Passkeys people sign in with (WebAuthn credentials). Public keys, not
-- secrets: a copy of the database signs nobody in with them.
CREATE TABLE passkeys (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id INTEGER NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    credential_id BLOB NOT NULL UNIQUE,
    name TEXT NOT NULL,
    -- The credential as the WebAuthn library keeps it, JSON: the public
    -- key and its algorithm, the signature counter and the backup flags.
    credential TEXT NOT NULL,
    created_at INTEGER NOT NULL DEFAULT (unixepoch()),
    last_used_at INTEGER
);

CREATE INDEX passkeys_user_id ON passkeys (user_id);

-- Keys people made for scripts and agents, which act as them. Only a
-- SHA-256 of the key is stored, so a copy of the database opens nothing.
CREATE TABLE api_keys (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id INTEGER NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('read', 'change')),
    key_hash BLOB NOT NULL UNIQUE,
    created_at INTEGER NOT NULL DEFAULT (unixepoch()),
    last_used_at INTEGER
);

CREATE INDEX api_keys_user_id ON api_keys (user_id);

-- Trips to watch: round trips, one-way trips and open jaws (out from A to B,
-- back from C to D). Airports are IATA codes joined by commas.
-- AUTOINCREMENT, so the id of a deleted trip is never given to another: a
-- check still running for it, or an old link to it, finds nothing.
CREATE TABLE trips (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id INTEGER NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    name TEXT,
    trip_type TEXT NOT NULL CHECK (trip_type IN ('round_trip', 'one_way', 'open_jaw')),
    origins TEXT NOT NULL,
    destinations TEXT NOT NULL,
    -- An open jaw's way back: where it leaves from and lands; '' for the
    -- other types.
    return_origins TEXT NOT NULL DEFAULT '',
    return_destinations TEXT NOT NULL DEFAULT '',
    earliest_departure TEXT NOT NULL,
    -- The last day to come back; for a one-way, the last day to leave.
    latest_return TEXT NOT NULL,
    -- Days from the departure to the return's departure; 0 for a one-way,
    -- so the rule for a trip that is over (no stay of the shortest length
    -- can still leave) holds for every type.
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
    created_at INTEGER NOT NULL DEFAULT (unixepoch()),
    -- The trip's sources in its order, names joined by commas; NULL for the
    -- server's default (every configured source, freshest first). Not part
    -- of the search: changing it keeps the trip's prices, history and
    -- alerts.
    sources TEXT,
    -- Most stops each way (0, 1 or 2) and the longest travel time each way
    -- in minutes; NULL for any. Part of the search.
    max_stops INTEGER,
    max_travel_minutes INTEGER,
    -- The days a trip may leave and come back on, as bits (Monday = 1,
    -- Tuesday = 2, ... Sunday = 64); 0 for any day. Part of the search.
    departure_weekdays INTEGER NOT NULL DEFAULT 0,
    return_weekdays INTEGER NOT NULL DEFAULT 0,
    -- How many people travel. Not part of the search: prices stay per
    -- person.
    passengers INTEGER NOT NULL DEFAULT 1,
    -- Set when the trip restarted because its owner's blocked airlines
    -- changed: its next first price records no alert. Cleared by that price
    -- or by a change of the trip's own search.
    quiet_restart BOOLEAN NOT NULL DEFAULT FALSE,
    -- What the trip sends: an alert for a new lowest price (and the first
    -- price), and a place in the weekly digest.
    new_low_alerts BOOLEAN NOT NULL DEFAULT TRUE,
    weekly_digest BOOLEAN NOT NULL DEFAULT TRUE,
    -- Each type with its own columns: a one-way has no stay or return days,
    -- and only an open jaw has a way back of its own.
    CHECK (trip_type != 'one_way'
        OR (min_stay_days = 0 AND max_stay_days = 0 AND return_weekdays = 0)),
    CHECK (CASE trip_type
        WHEN 'open_jaw' THEN return_origins != '' AND return_destinations != ''
        ELSE return_origins = '' AND return_destinations = '' END)
);

CREATE INDEX trips_user_id ON trips (user_id);
CREATE INDEX trips_due ON trips (next_check_at) WHERE NOT paused;

-- The cheapest options known, one per route out, departure day and source
-- (sources answer with the cheapest per day); the trip shows the cheapest
-- (the fresher source at the same price). Each check replaces the days it
-- saw and adds new ones; one past expires_at (the observation plus the
-- source's staleness age), or that has left, is dropped.
CREATE TABLE trip_options (
    trip_id INTEGER NOT NULL REFERENCES trips (id) ON DELETE CASCADE,
    user_id INTEGER NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    origin TEXT NOT NULL,
    destination TEXT NOT NULL,
    departure_date TEXT NOT NULL,
    -- The way back, all three NULL for a one-way.
    return_date TEXT,
    return_origin TEXT,
    return_destination TEXT,
    price_minor INTEGER NOT NULL,
    currency TEXT NOT NULL,
    airline TEXT,
    flight_number TEXT,
    stops_out INTEGER,
    stops_back INTEGER,
    duration_out_minutes INTEGER,
    duration_back_minutes INTEGER,
    source TEXT NOT NULL,
    -- For two separate tickets, the way out's.
    booking_url TEXT,
    -- When the trip is two separate tickets (an open jaw of two one-way
    -- fares): the way back's ticket, its part of price_minor and its
    -- booking link. NULL when one ticket covers the trip.
    return_price_minor INTEGER,
    return_booking_url TEXT,
    -- The way back's airline and flight, when its source names them.
    return_airline TEXT,
    return_flight_number TEXT,
    observed_at INTEGER NOT NULL,
    expires_at INTEGER NOT NULL,
    PRIMARY KEY (trip_id, origin, destination, departure_date, source),
    -- The way back's date and airports come together; a second ticket and
    -- the way back's flight only with a way back.
    CHECK ((return_date IS NULL) = (return_origin IS NULL)
        AND (return_date IS NULL) = (return_destination IS NULL)),
    CHECK (return_date IS NOT NULL OR (return_price_minor IS NULL
        AND return_booking_url IS NULL AND return_airline IS NULL
        AND return_flight_number IS NULL)),
    CHECK (return_booking_url IS NULL OR return_price_minor IS NOT NULL)
) WITHOUT ROWID;

CREATE INDEX trip_options_user_id ON trip_options (user_id);

-- The best option after each successful check that left one.
CREATE TABLE price_history (
    id INTEGER PRIMARY KEY,
    trip_id INTEGER NOT NULL REFERENCES trips (id) ON DELETE CASCADE,
    user_id INTEGER NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    checked_at INTEGER NOT NULL,
    price_minor INTEGER NOT NULL,
    currency TEXT NOT NULL,
    -- The airlines of the option that set the price (one of them on a tie),
    -- out and back, NULL when the source named none: a list that adds an
    -- airline makes the trips whose prices it set forget them (never their
    -- history).
    airline TEXT,
    return_airline TEXT
);

CREATE INDEX price_history_trip ON price_history (trip_id, checked_at);
CREATE INDEX price_history_user_id ON price_history (user_id);

-- Answers of price sources by request, shared by every trip that asks the
-- same thing. Public prices, not user data. reuse_secs: how long the answer
-- is reused, decided when it is stored (longer for a route a source does
-- not fly).
CREATE TABLE price_cache (
    cache_key TEXT PRIMARY KEY,
    fetched_at INTEGER NOT NULL,
    quotes TEXT NOT NULL,
    reuse_secs INTEGER NOT NULL
) WITHOUT ROWID;

-- Checks out of schedule a user asked for (Check now, a new trip, a changed
-- search), to cap them per hour. Rows older than an hour are deleted.
CREATE TABLE immediate_checks (
    user_id INTEGER NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    requested_at INTEGER NOT NULL
);

CREATE INDEX immediate_checks_user ON immediate_checks (user_id, requested_at);

-- A new lowest price to tell a trip's owner about. It is written in the same
-- transaction as the check that found it, so a saved check never loses its
-- alert and never makes two; it replaces the trip's undelivered ones, and a
-- new search deletes them. The checker then delivers it to each URL on its
-- own, retrying with a backoff. The option is copied: the message shows what
-- the check found. Ids are never given again, here and in digests, so a slow
-- delivery cannot mark a newer message as sent.
CREATE TABLE alerts (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    trip_id INTEGER NOT NULL REFERENCES trips (id) ON DELETE CASCADE,
    user_id INTEGER NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    -- first_price: the first check that found a price since the search
    -- changed; new_low: lower than every price before it.
    kind TEXT NOT NULL CHECK (kind IN ('first_price', 'new_low')),
    price_minor INTEGER NOT NULL,
    -- The lowest price before this one; NULL for first_price.
    previous_minor INTEGER,
    currency TEXT NOT NULL,
    origin TEXT NOT NULL,
    destination TEXT NOT NULL,
    departure_date TEXT NOT NULL,
    return_date TEXT,
    return_origin TEXT,
    return_destination TEXT,
    airline TEXT,
    stops_out INTEGER,
    stops_back INTEGER,
    booking_url TEXT,
    return_price_minor INTEGER,
    return_booking_url TEXT,
    return_airline TEXT,
    created_at INTEGER NOT NULL,
    attempts INTEGER NOT NULL DEFAULT 0,
    next_attempt_at INTEGER NOT NULL,
    -- SHA-256 (hex) of each URL that needs nothing more: delivered, or
    -- refused by Apprise. One per line; never the URLs themselves.
    done_urls TEXT NOT NULL DEFAULT '',
    -- The same for each URL whose last call failed: the next round tries
    -- them after the others.
    failed_urls TEXT NOT NULL DEFAULT '',
    -- How many URLs Apprise refused: the alert then ends failed.
    refused_urls INTEGER NOT NULL DEFAULT 0,
    -- When it reached every URL, or when delivery ended without that (a
    -- refused URL, or still failing a day later). Both NULL while pending.
    sent_at INTEGER,
    failed_at INTEGER,
    -- Why the last attempt failed: unreachable, refused or failed; never a URL.
    last_error TEXT,
    -- The trip's passengers when the alert was recorded, for the total in
    -- its message.
    passengers INTEGER NOT NULL DEFAULT 1
);

CREATE INDEX alerts_pending ON alerts (next_attempt_at)
    WHERE sent_at IS NULL AND failed_at IS NULL;
CREATE INDEX alerts_trip_id ON alerts (trip_id);
CREATE INDEX alerts_user_id ON alerts (user_id);

-- A new search (airports, dates, stay or currency) makes the trip's
-- undelivered alerts describe a trip that no longer exists.
CREATE TRIGGER alerts_new_search AFTER UPDATE OF search_revision ON trips
WHEN NEW.search_revision <> OLD.search_revision
BEGIN
    DELETE FROM alerts WHERE trip_id = NEW.id AND sent_at IS NULL AND failed_at IS NULL;
END;

-- Calls sent to each source per UTC day, retries included, counted before
-- each one is sent; the caps of a source with a quota are checked against
-- them. Only this month and the last are kept. Not user data.
CREATE TABLE source_usage (
    source TEXT NOT NULL,
    day TEXT NOT NULL,
    calls INTEGER NOT NULL,
    PRIMARY KEY (source, day)
) WITHOUT ROWID;

-- Sources held for the whole server until `until`: one that asked to wait,
-- refuses us or answers in a shape we cannot read. reason: the failure
-- kind. Not user data.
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
-- quota. left_out: routes and days it had prices for, none of which passed
-- the trip's filters, in its last check.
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
    left_out INTEGER NOT NULL DEFAULT 0,
    -- Routes and days with a one-way fare that passed the filters, out and
    -- back: with no price, which half of the trip was found.
    fares_out INTEGER NOT NULL DEFAULT 0,
    fares_back INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (trip_id, source)
) WITHOUT ROWID;

CREATE INDEX trip_sources_user_id ON trip_sources (user_id);

-- Each account's weekly digests (one message with its active trips),
-- written when one is due, with its text, then delivered like an alert
-- (same columns, same retries). A row counts as the week's digest whatever
-- became of it, so no week gets two.
CREATE TABLE digests (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id INTEGER NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    -- The weekday and hour it was for.
    due_at INTEGER NOT NULL,
    title TEXT NOT NULL,
    body TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    next_attempt_at INTEGER NOT NULL,
    done_urls TEXT NOT NULL DEFAULT '',
    failed_urls TEXT NOT NULL DEFAULT '',
    refused_urls INTEGER NOT NULL DEFAULT 0,
    sent_at INTEGER,
    failed_at INTEGER,
    -- NULL on a given up digest once its owner saved the URLs or a test
    -- reached them all: Settings stops showing it, the row still counts.
    last_error TEXT,
    UNIQUE (user_id, due_at)
);

CREATE INDEX digests_pending ON digests (next_attempt_at)
    WHERE sent_at IS NULL AND failed_at IS NULL;

-- Each official list as the server last read it, one row per list, seeded
-- from the bundled copy at start and replaced only by a refresh that passes
-- every check, or by a newer bundled copy.
CREATE TABLE safety_lists (
    id TEXT PRIMARY KEY,
    -- The date the official page gives the file, YYYY-MM-DD.
    list_date TEXT NOT NULL,
    -- Airline rows on the sheet and how many have an ICAO designator: what
    -- the next refresh is held against.
    sheet_rows INTEGER NOT NULL,
    designated_rows INTEGER NOT NULL,
    -- JSON: [{"code", "name", "state"}], sorted by IATA code.
    airlines TEXT NOT NULL,
    -- When the airlines last changed, the last refresh that was used, and
    -- the last one started (recorded before downloading, so a refresh that
    -- ends the process is not repeated at every start).
    changed_at INTEGER NOT NULL,
    checked_at INTEGER,
    attempted_at INTEGER,
    -- The first refresh that could not be used since the last one that
    -- was, and why; NULL when the last one was used.
    failed_at INTEGER,
    failure TEXT
);
