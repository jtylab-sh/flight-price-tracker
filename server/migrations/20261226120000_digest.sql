-- The weekly digest (once a week, one message per account with its active
-- trips) and what each trip sends.

-- What each trip sends: an alert for a new lowest price (and the first
-- price), and a place in the weekly digest. Existing trips send both, as
-- before.
ALTER TABLE trips ADD COLUMN new_low_alerts BOOLEAN NOT NULL DEFAULT TRUE;
ALTER TABLE trips ADD COLUMN weekly_digest BOOLEAN NOT NULL DEFAULT TRUE;

-- The same two for the account: only what a new trip starts with.
ALTER TABLE users ADD COLUMN new_low_alerts BOOLEAN NOT NULL DEFAULT TRUE;
ALTER TABLE users ADD COLUMN weekly_digest BOOLEAN NOT NULL DEFAULT TRUE;

-- Each account's digests, written when one is due, with its text, then
-- delivered like an alert (same columns, same retries). A row counts as the
-- week's digest whatever became of it, so no week gets two. Times are Unix
-- seconds.
CREATE TABLE digests (
    id INTEGER PRIMARY KEY,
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
