-- Where an account's alerts go: Apprise URLs, one per line; NULL for none.
-- They hold tokens, so they are never logged and the API shows them masked.
ALTER TABLE users ADD COLUMN apprise_urls TEXT;

-- A new lowest price to tell a trip's owner about. It is written in the same
-- transaction as the check that found it, so a saved check never loses its
-- alert and never makes two; it replaces the trip's undelivered ones, and a
-- new search deletes them. The checker then delivers it to each URL on its
-- own, retrying with a backoff. The option is copied: the message shows what
-- the check found. Times are Unix seconds.
CREATE TABLE alerts (
    id INTEGER PRIMARY KEY,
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
    return_date TEXT NOT NULL,
    airline TEXT,
    stops_out INTEGER,
    stops_back INTEGER,
    booking_url TEXT,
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
    last_error TEXT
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
