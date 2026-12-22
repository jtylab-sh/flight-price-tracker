-- Trip filters, passengers and blocked airlines. Every column has a default
-- that restricts nothing, so a trip from before keeps its search, its prices
-- and its lowest price: nothing restarts and nothing alerts.

-- Most stops each way (0, 1 or 2) and the longest travel time each way in
-- minutes; NULL for any. Part of the search.
ALTER TABLE trips ADD COLUMN max_stops INTEGER;
ALTER TABLE trips ADD COLUMN max_travel_minutes INTEGER;
-- The days a trip may leave and come back on, as bits (Monday = 1, Tuesday
-- = 2, ... Sunday = 64); 0 for any day. Part of the search.
ALTER TABLE trips ADD COLUMN departure_weekdays INTEGER NOT NULL DEFAULT 0;
ALTER TABLE trips ADD COLUMN return_weekdays INTEGER NOT NULL DEFAULT 0;
-- How many people travel. Not part of the search: prices stay per person.
ALTER TABLE trips ADD COLUMN passengers INTEGER NOT NULL DEFAULT 1;
-- Set when the trip restarted because its owner's blocked airlines
-- changed: its next first price records no alert. Cleared by that price or
-- by a change of the trip's own search.
ALTER TABLE trips ADD COLUMN quiet_restart BOOLEAN NOT NULL DEFAULT FALSE;

-- IATA codes of the airlines the account never wants, sorted, joined by
-- commas; NULL for none. Options flown by them are never saved.
ALTER TABLE users ADD COLUMN blocked_airlines TEXT;

-- The trip's passengers when the alert was recorded, for the total in its
-- message.
ALTER TABLE alerts ADD COLUMN passengers INTEGER NOT NULL DEFAULT 1;

-- Routes and days a source had prices for, none of which passed the trip's
-- filters, in its last check.
ALTER TABLE trip_sources ADD COLUMN left_out INTEGER NOT NULL DEFAULT 0;
