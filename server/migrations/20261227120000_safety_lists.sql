-- The official air safety lists whose airlines an account leaves out
-- (`safety_lists`), their keys joined by commas; NULL for none. Existing
-- accounts start with none, so an upgrade changes nobody's prices; a new
-- account starts with every list.
ALTER TABLE users ADD COLUMN safety_lists TEXT;

-- Each official list as the server last read it, one row per list, seeded
-- from the bundled copy at start and replaced only by a refresh that passes
-- every check. Times are Unix seconds.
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

-- The airline of the option that set each check's best price (one of them
-- on a tie), NULL when the source named none and for rows written before
-- this column: a list that adds an airline makes the trips whose prices it
-- set forget them (never their history).
ALTER TABLE price_history ADD COLUMN airline TEXT;
