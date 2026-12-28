# Architecture

One container runs one Rust binary, `fpt`. It serves the JSON API under
`/api` and the built web app for every other path, and keeps its data in one
SQLite file on the `/data` volume.

```
browser ──> fpt (port 8080) ──> SQLite file (/data/fpt.db)
                 ├── price checker ──> SerpApi, Ryanair, Travelpayouts
                 └── alert sender ──> Apprise API (sidecar) ──> ntfy, email, ...
```

## Server (`server/`)

- **HTTP**: axum. `http::app` builds the whole router: the API from
  `http/api.rs`, the web app from `http/static_files.rs`, then the shared
  layers (security headers, request id, tracing). The content security
  policies are in `http/content_security.rs`: one for the web app's pages and
  files, one that allows nothing for the API. The app's names the inline
  script of `index.html` and the two styles React Aria adds by their hashes,
  and the map's host; a test of the web app (`web/build/contentSecurity.test.ts`)
  fails when one of them changes there and not here. Connections send at once
  (`TCP_NODELAY`, `server.rs`): a file's body is not held back until the
  browser confirms its headers.
- **API description**: handlers are annotated with utoipa. The same router
  produces the OpenAPI description, so it cannot drift from the code. It is
  committed as `docs/openapi.json`.
- **Database**: SQLite through sqlx, in WAL mode. One schema,
  `server/migrations/0001_schema.sql`, embedded in the binary and applied to
  a new database. Before 1.0 it is edited in place: a database made from
  another version of it is refused at startup with its file name, never
  changed or deleted. `server.rs` takes the port and then a lock
  (`db::lock`, on a file next to the database) before anything else starts:
  a second server on the same database would check every trip and send every
  alert twice, so it stops there. The system frees the lock when the process
  ends, also when it is killed. The commands that run beside the server
  take no lock.
- **Config**: one clap struct (`config.rs`) read from the environment.
- **Logs**: `tracing`, set up once in `telemetry.rs`, written to stderr.
  What an operator cannot do without (the first-run setup code, a database
  that could not be locked, why the server stopped) is logged for the target `telemetry::ALWAYS`, which no
  `LOG_LEVEL` hides. A `LOG_LEVEL` it does not understand is `info`, and says
  so.
- **Errors**: one `AppError` type, answered as `application/problem+json`,
  with stable codes for the web app to word (`error/refusal.rs`,
  `error/codes.rs`).
- **Accounts** (`auth/`): argon2id passwords, sessions in SQLite (only a
  hash of each token is stored), a `CurrentUser` extractor for endpoints that
  need an account and an `Admin` one for the admin's, a sign-in throttle and
  a cross-origin check on writes (`http/csrf.rs`). The first account, the
  admin, is created with a one-time setup code from the log; every other
  comes from an invite (`auth/invites/`: single use, 7 days, only a SHA-256
  of the token stored, used up in the same transaction that creates the
  account). Every table of an account's things has `user_id` with
  `ON DELETE CASCADE`, so removing an account (`auth/users.rs`) takes all of
  it, sessions included, in one statement that also refuses the last admin;
  ids are `AUTOINCREMENT`, never given again. A sign-in or a change
  that misses its account's row, because the admin removed the account
  meanwhile, answers 401 (`AppError::of_account`); any other database error
  is a logged 500. Usernames are ASCII letters,
  digits, dots, underscores and hyphens, starting and ending with a letter
  or digit, unique without regard to case (`COLLATE NOCASE`), so no two
  look alike. A password is checked only in one of two turns
  (`auth/password.rs`), and the attempt counts as failed from the moment it
  has its turn until the password proves right. So guesses sent together
  cannot slip past the count, right passwords sent together do not add up,
  and a sign-in answered `503` (no turn in 5 seconds) costs nothing. The
  throttle keeps one count per username, for an account under its stored
  password hash, so `fpt reset-password`, another process, starts a new
  one; one per account for failed passkey signatures, one for wrong setup
  codes and one for wrong API keys; its own keys start with a control
  character, so no username meets them. Invites are not throttled: their tokens cannot be guessed, and
  a shared count would let anyone hold back a real invitee. Refusals anyone
  can cause without an account (a made-up invite, an unknown ceremony or
  passkey) are logged at `debug`, so they cannot fill the log. Removing a
  passkey ends the account's other sessions, and `fpt reset-password` ends
  them all and removes the passkeys and API keys, so no one who took over
  the account stays in.
- **Passkeys** (`auth/passkeys/`): webauthn-rs (pure Rust, RustCrypto; no
  OpenSSL) does every ceremony and cryptographic check; this code keeps the
  state. It is on only when `PUBLIC_URL` is `https` with a host name (or
  `http://localhost`), whose host is the relying party id and whose origin
  is the only one allowed. Ceremonies live in memory (`ceremonies.rs`), each
  under a random id for 5 minutes, taken out on its first answer whatever
  it is, at most 1024 at once (the oldest goes); a registration also
  belongs to the account that started it. Passkeys are discoverable and
  carry the account's random `passkey_handle` as their user handle, so a
  sign-in names no username; the handle and the credential id must both
  match a stored passkey before the library checks the signature. The
  library's credential record is stored as JSON and updated after each
  sign-in (signature counter, backup state), in the same transaction as the
  new session and only if the passkey is still there, so a passkey removed
  during a sign-in opens no session. The webauthn crates log
  challenges and credentials at trace level and a client's failures at
  error level, so `telemetry.rs` drops every event of a `webauthn` target
  with a filter of its own, which no `LOG_LEVEL` directive can turn back
  on; the handlers log the outcome instead. A ceremony that is unknown or
  expired, or pushed out of the store by a flood of others, fails without
  counting against anyone: only a signature checked against one of the
  account's passkeys counts.
- **API keys** (`auth/api_keys/`): random, shown once, stored as a SHA-256.
  One table in `access.rs` lists every endpoint a key may call and the kind
  it takes; a layer over the whole API refuses a request with a key
  anywhere else and hands the person the key acts for, never as an admin,
  to the same `CurrentUser` the handlers use for a session. So handlers do
  not know about keys, and a new endpoint is closed to them until it is in
  the table. The OpenAPI description is completed from it. What a key may
  do and why: [api.md](api.md#api-keys).
- **MCP server** (`mcp/`): one endpoint, `/api/mcp`, with six tools for AI
  agents. [rmcp](https://github.com/modelcontextprotocol/rust-sdk), the
  official SDK, does the protocol (its versions, headers and errors)
  without sessions, so nothing is kept between requests; `mcp/tools.rs`
  says what each tool is and calls `trips/service.rs`, as the HTTP handlers
  do. The arguments' schemas come from the types and comments the OpenAPI
  description is made of (`mcp/schema.rs`). rmcp logs a client's
  mistakes with whatever the client sent, so `telemetry.rs` drops all its
  events, as it does for webauthn.
- **Trips** (`trips/`): the trips API, its validation and queries. What can
  be done with a trip is in `trips/service.rs`, for the HTTP handlers and
  the MCP tools alike. Every query takes the user id, and another user's
  trip answers 404. An edit reads the trip and saves it in one transaction,
  so two edits of different fields at the same moment are both kept. Reads
  send a weak ETag (`http/etag.rs`) and answer `304` to `If-None-Match`.
- **Price sources** (`providers/`): see below.
- **Limits** (`trips/`): at most 50 trips per account, a new search must
  start within 365 days, and 10 immediate checks (Check now, a new trip, a
  changed search) per account and hour, counted in `immediate_checks`. Check
  now on a trip that is due already, or being checked, takes none; a changed
  search always takes one, as the check under way is for the old search.
  Explore has its own limit (see [Explore](#explore)). These
  bound the calls one account can cause. `GET /api/server` returns them with
  the validation limits, so the web app never hard-codes them.
- **Price checker** (`checker/`): see below.
- **Explore** (`explore/`): see below.
- **Describe your trip** (`describe/`): see below.
- **Alerts** (`alerts/`): see below.

### Price sources

Each source implements the `Provider` trait: its capabilities (the gap
between calls, how long an answer stays fresh, how long its prices stay
valid, its caps), `plan` (a query, and the date pairs found promising so far,
become requests, each with a stable cache key) and `fetch` (one request,
answered as round trip quotes or one-way legs). Text from a source is
kept only in the shape it must have (`providers/answer.rs`): an airline is a
code of two letters or digits, a flight number 3 to 8. Anything else is
dropped, not the price; an airline dropped is unknown, so the price is left
out once any airline is blocked. The `Engine` owns the rest,
the same for every source:

- **Order** (`engine.rs`): a check asks the trip's sources
  (`trips.sources`), the configured ones only, or every configured source
  when it has no list. Sources without a quota are asked first and the ones
  with a quota last (a stable sort, so the trip's order decides among
  each), so a quota is spent on what the free sources found. When none of a
  trip's sources is configured, the fallback is the configured sources
  without a quota: a source that costs is asked only for trips that chose
  it or take the default. Each source is told the date pairs the trip's
  stored options and the sources before it found, cheapest first.
- **Per source** (`run.rs`, `finish.rs`): the request cache in SQLite
  (`price_cache`; trips asking the same thing share a call; an answer
  without any price is reused for the source's `no_data_for`, a week for
  Ryanair, when every request of the check in its group had none
  (`Provider::group`, a route for Ryanair: one it does not fly costs no
  calls meanwhile), else for a day at most (a month not on sale yet)), pacing
  (`pacing.rs`: one call at a time, with a gap between them, and none before
  a short `Retry-After` the source sent, whichever trip it came from),
  retries of rate limits and server errors (never for a source with a
  quota: a failed search may have been billed, so a check sends each one
  once), and filtering quotes to the query's window and stay range.
  One-way legs become the trip type's options (`pairing.rs`): each one as
  it is for a one-way, else for each departure leg the cheapest return leg
  in the same currency within the stay range (see [Trip types](#trip-types)). A request the source refuses gives no quotes and the others go
  on; the source stops on a failure that hits every request (source down,
  rate limited, token refused, blocked) and, for a source with a quota, on
  any other failure unless its answer says the call was not billed
  (`FetchError::free`). Each source's result is its cheapest quote per route
  and departure day, and a report (`SourceCheck`): answered with how many
  prices, skipped (monthly cap, daily share, trip interval, currency) or
  failed (the failure kind, and the hold when the source is held).
- **Holds** (`holds.rs`, table `source_holds`): a source is held for the
  whole server, and not called until the hold ends, when it asks to wait
  longer than a minute (`Retry-After`, a day at most), when it refuses us
  without a token, redirects or answers a page in place of JSON (an hour:
  it blocks us or moved; `FetchError::cause` is `Blocked`), and when it has
  a quota and sends an answer we cannot read right after another failure (a
  day, logged as an error: its format may have changed, and each such answer
  may be billed). Holds survive a restart and show in `GET /api/server` and
  in the trip's report.
- **Failing** (`Paced::failing`): a source that is down, or whose answers
  we cannot read, is not held otherwise, since it may fail for one trip's
  route alone and a hold would take its prices from everybody's trips. Once
  a request failed, retries included, each one is sent only once until the
  source answers again: a source that hangs costs the first trip its two
  minutes and each later one about 30 seconds.
- **Idle connections** (`http.rs`): a connection without calls for 4 seconds
  is not used again. A source closes an idle one when it likes, and a call
  sent at that moment gets no answer. Explore sends a call lost in its first
  5 seconds again, once.
- **Currency**: Ryanair answers some currencies in another one without a
  word. An answer with fares, none in the trip's currency, is no data for
  the trip, not a failure: the report says `currency`, and the trip does not
  ask Ryanair again until its search changes.
- **Caps** (`usage.rs`): every call is counted per source and UTC day in
  `source_usage`, sources without caps too. Before each call (a retry
  included) one SQL statement adds it only if the month's total is under the
  monthly cap and the day's under the daily share: what the days before
  left of the monthly cap, divided by the days left in the month, rounded
  up, so the month's calls last the month. SQLite runs one write at a time,
  so two checks, or a check and a restarted server, can never both take the
  last call. A failed call counts too, whatever the source says about
  billing it, and so does one that never reached the source: at worst a cap
  is reached early. Rows older than the previous month are deleted.
- **Turns**: a source with a quota is asked for a trip at most once per
  trip interval, counted from when it was last asked (`trip_sources.tried_at`,
  answered or not, kept across edits). When the trips using it times its
  calls per check need more than the daily share, the interval stretches to
  what the share covers, so the trips checked first after midnight do not
  take every day's share; the source's prices are kept as much longer.
- **Fallback**: a capped source is skipped; a held source is failed without
  a call; either way the next source is asked. The check fails only when no
  source answered and one failed.

Nothing outside `providers/` knows which source answered: the checker gets
quotes (each carrying its source and validity) and the reports. Answers are
read with 1 MiB at most, without following redirects (they would carry a key
elsewhere). An entry a source cannot read is skipped with a warning; an
answer with entries but none readable, or without the part that holds them,
counts as a bad answer, so a change in the source's format shows as failed
checks. A price per person below a small fixed amount (`Currency::is_fare`:
1, 10, 100 or 1000 units by currency, well under any real fare, not a
converted value) is an entry that cannot be read: as the lowest price seen it
would alert, and keep every real low after it from alerting. What a failure
quotes of an answer is logged without our key or token, cut to 200 characters
and escaped.

- **Travelpayouts**: one `grouped_prices` call per origin, destination and
  departure month for a round trip; for a one-way or an open jaw one
  `prices_for_dates` call with `one_way=true` per route, direction and
  month, the cheapest one-way fare per day. Prices kept 48 hours. A booking
  link that is not a plain path on the Aviasales site is dropped, its price
  kept.
- **Ryanair** (opt in): one `cheapestPerDay` call per route, direction and
  month, the cheapest one-way fare per day, paired by the engine; prices kept
  24 hours. A fare sold out or unavailable is not a price.
- **SerpApi**: Google Flights round trips, and one-way trips (`type=2`, in
  flight searches and the calendar), never open jaws. Without known date pairs, Google's
  price calendar for the first origin and destination (60 departure days a
  search); with them, a search per date pair (3 at most) covering every
  origin and destination. The key is added to the sent URL only, never to
  the cache key, an error detail or a log. SerpApi's documentation says
  failed searches (`"status": "Error"`, or an HTTP error) are not billed;
  this is not confirmed, so they count like the others. A 429 holds it for a
  day (the plan's searches, or the hour's, are used up). Its prices are kept 12
  hours longer than its trip interval, so they last until its next check.
  Written from SerpApi's public documentation, not yet run against the real
  service: what is not confirmed is listed in
  [configuration](configuration.md#serpapi-not-confirmed-yet).

### Explore

`GET /api/explore` answers "where can I go cheaply": the cheapest round trip
to every destination from a few airports, leaving in one month, for a stay
range, in the server's currency. Only Travelpayouts answers that in one call
(`providers/explore.rs`): `prices_for_dates` without a destination or return
date gives every round trip from one airport in the month, any destination,
any stay, cheapest first. It returns 1000 fares at most and cuts the dearest
beyond that, which is logged as a warning (Malpensa had 465 in a month). One
call per origin airport: a city code (`MIL`) gives fewer fares per airport
than its airports one by one. The source has no stay filter, so
`explore/search.rs` keeps the fares that leave in the month (today or later)
with a stay in range, from the asked airports, under the highest price,
direct when asked, that pass the account's blocked airlines and safety lists
(`trips::left_out`, applied by `Filters::passes` as for trips), and then the
cheapest per destination airport: at the same price the earlier departure,
then the code. Each answer is checked before it is cached (`providers/explore.rs`):
both airports of a fare upper case and in `data/airports.json` (or the fare
is dropped); an answer with fares but none kept is refused as a
changed format, like any unreadable answer.

- **What the prices are**: Travelpayouts' cached fares, found by Aviasales
  users over the last days (in a check on 2026-12-22, up to 7 days old), not
  a live search. A destination or date nobody searched is missing.
  `observedAt` is when this server asked.
- **Cache**: answers go into the request cache (`price_cache`) under their
  own key (airport, month, currency, direct), reused for an hour
  (Travelpayouts' `fresh_for`), whoever asks. The stay, price and blocked
  airlines are applied after the cache, so changing them never calls the
  source. Identical searches at the same time make one call: each key has
  a lock, and whoever waited for it reads the cache, or gets the failure
  when that call failed (kept only while searches wait, never a hold). The
  answer carries an ETag.
- **Apart from the checker**: Explore calls from the request, with its own
  client and no pacing, so it never waits for a check or delays one. At
  most two Explore calls run at once for the whole server, so a script
  cannot spend the shared token's 600 calls a minute. Its calls are counted
  in `source_usage` with the checker's (Travelpayouts has no cap).
- **Limit**: an account's searches cause 144 calls an hour at most (a year
  of months from 12 airports), counted in memory from its first call; then
  a search that needs a call answers `429 explore_calls_used` with
  `Retry-After`, and one answered from the cache still works. It also
  bounds the cache, whose answers are deleted once their hour is over.
- **Holds and failures**: a held source is not asked; a call whose answer
  says to wait (`Retry-After`, short or long) or finds us blocked holds the
  source for that long (a long wait or a block as a check would,
  `pacing::hold_for`), for the checker too. A search waits 20 seconds for
  the source at most. The answer is then a `503` without a `code`, its
  `detail` saying whether Travelpayouts is missing, held or did not
  answer, with `Retry-After` when known. Every airport of the search is
  asked to the end, so the answers that came are cached and a retry asks
  only the airport that failed. A call of Explore's that fails without
  saying to wait holds nothing: a checked trip finds out by itself.
- **Not in it**: Ryanair (its round trip fare finder is another endpoint and
  answer shape, not small on top of the existing client), SerpApi (it costs).

### Describe your trip

`POST /api/describe-trip` turns what a person typed into a draft of a trip,
for them to check and save. Off without `DESCRIBE_API_KEY`.

- **The call** (`describe/model.rs`): one request to Anthropic's Messages API
  over the sources' HTTP client, never repeated. Any failure is one `503`;
  the log says which, without the provider's message, which can quote the
  text.
- **The question** (`describe/prompt.rs`): fixed instructions with today's
  date, and a JSON schema the answer must have. The text goes alone in the
  user message.
- **The answer** (`describe/answer.rs`) is somebody else's data. It is read
  into strict types: an unknown field, a date that does not exist or a
  negative number makes it unusable. The model names places, and
  `airports::of_place` finds their airports in our own table: in the country
  when one is given, whole words only, the best match, the biggest ones (Milan
  is Bergamo, Linate and Malpensa). A name that fits several countries is
  answered in `notFound`. The trip's rules are not looked at: the form shows
  what breaks one, and `POST /api/trips` checks a draft as any trip.
- **The [limits](configuration.md#describe-your-trip)**: per person with the
  limiter Explore uses (`limiter.rs`), then per month in `source_usage` as
  `describe`, which is no source, so `usage::used` leaves it out.
- **In the app** (`features/trips/describe.ts`): one press is one call. A
  draft takes the place of Explore's values in a new Add trip form, which
  shows its problems at once. A save drops a text still being read, so its
  answer never replaces a form on its way to the server. The server gives the
  model 20 seconds, less than the 25 the app waits, so a slow model is
  answered with the server's `503` and not cut off. An answer that comes
  while sign-in hides the page fills the form once the same person is back.

### Trip types

A trip is a `round_trip`, a `one_way` or an `open_jaw` (`TripType`, one
model with a type, not three). An open jaw goes out from `origins` to
`destinations` and back from `return_origins` to `return_destinations`
(the origins unless the trip names others); a one-way has no way back, its
stays are 0 in the database (so the SQL rule for a trip that is over holds
for every type) and `null` in the API, and its `latest_return` is the last
day it may leave. Everything after the sources is one path for the three:
the checker, the options, history, lowest price, alerts and the weekly
summary only see an option with or without a way back.

- **Asking** (`ways.rs`): `Query::one_way_months` lists the one-way
  calendars a type needs, every route out per departure month and every way
  back per return month (none for a one-way). Ryanair asks them for every
  type; Travelpayouts for the types it has no round trip fare for.
  `Capabilities::open_jaw` says whether a source prices open jaws; the
  engine leaves the others out of an open jaw's check as if they were not
  configured, and their quota (`usage::stretch`) does not count open jaws
  among the trips that share it.
- **Pairing** (`pairing.rs`): a one-way leg is an option on its own; for an
  open jaw, the cheapest way back from any of its airports within the stay
  range. That option is two separate tickets (`Quote::return_ticket`: the
  way back's price and booking link; `booking_url` books the way out; the
  way back's airline and flight in `return_airline` and
  `return_flight_number`), and the trip, alert and weekly summary say so. A
  real open-jaw ticket on a full-service airline can be cheaper than the two
  one-way fares; no source here prices one, so that cheaper ticket is not
  found, and on long-haul routes the two one-ways often cost far more.
  Pairing runs on one source's answer (`finish`), so a way out from one
  source is never paired with a way back from another: each option, report
  and cache entry belongs to one source. A source that makes the trip of
  one-way fares counts the route and days with a fare that passed the
  filters each way (`SourceCheck::fares_out` and `fares_back`), so with no
  price a screen can say "found the way out, nothing back yet" (or the
  reverse) rather than "no flights".
- **No source for the type**: `TripSettings::prices` says whether a
  configured source prices a type. A trip without one has the status
  `no_source` and no next check, and the API refuses to make a trip of
  that type, or change one into it, while the server has other sources.
- **SerpApi** could ask for a multi-city search (`type=3`), but what the
  first answer's price covers is not documented, the second leg needs a
  `departure_token` from it (another paid search per date pair), its
  calendar has no multi-city, and no one could try it without a key: it
  prices round trips and one-way trips only. A one-way search's calendar
  days without a return date are read only when a one-way was asked
  (Travelpayouts' entries without `return_at` too), so a changed round trip
  answer still shows as a bad answer.
- **Filters** hold for each leg: stops, travel time and blocked airlines
  (the account's list and its safety lists) out and back,
  `returnWeekdays` on the way back's date. A list that adds an airline
  forgets the options and lowest price it set on either ticket. Ryanair's travel
  time estimate needs both ways on the same two airports, so it holds for
  round trips only: a Ryanair one-way or open jaw has an unknown travel time
  and is left out while `maxTravelMinutes` is set. Travelpayouts' one-way
  `duration` counts the waits between flights (`duration_to` does not), so
  it is a one-way fare's travel time.
- **Stored**: `trip_options` and `alerts` keep the way back (`return_date`,
  `return_origin`, `return_destination`, all NULL for a one-way) and, for
  two tickets, `return_price_minor`, `return_booking_url` and
  `return_airline` (`trip_options` also `return_flight_number`). The
  option's key stays the route out, departure day and source. History rows
  are a price per check, the same for every type, with the airline of each
  ticket. CHECKs in the schema tie a type to its columns: a one-way's stays
  and return weekdays are 0, only an open jaw has return airports, and an
  option's way back is all there or all NULL.

### Filters and passengers

A trip may limit its options (`providers/filters.rs`): the most stops each
way (`maxStops`, 0 to 2), the longest travel time each way, stopovers
included (`maxTravelMinutes`), and the weekdays it may leave and come back
on (`departureWeekdays`, `returnWeekdays`, the weekday of the local
departure date; empty for any). An account may block airlines
(`users.blocked_airlines`, codes from `data/airlines.tsv`) and turn on
official safety lists (`users.safety_lists`, see below); what it leaves out
is the union of the two (`safety_lists::left_out`). All of them go into the
query, so a change is a new search like a change of dates; the blocked
airlines are added by the checker only (`DueTrip::query`), so an edit of the
trip compares its own filters.

- **Dates** (`fit.rs`): the weekdays narrow the dates a source is asked
  for (`Query::fits_dates`). When no date pair in the window fits the stay
  range and the weekdays, no source is asked and each reports `no_dates`;
  so does a source that had nothing left to ask.
- **Applied before saving** (`finish.rs`): one-way legs are filtered before
  pairing, so a departure gets the cheapest return that passes; round trips
  are filtered after. A filtered out price is never stored, shown or
  alerted on. The report counts the route and departure days that had
  prices but none that passed (`leftOut`), so the web app can say "4
  prices, 2 left out by your filters"; nothing passing is an answer, not a
  failure.
- **Unknown data**: a value the source does not give passes a filter only
  when it cannot break it, or when the source applied the same filter on
  its side (`Provider::vouches`). Otherwise the price is left out while the
  filter is set. A price with no airline is left out once any airline is
  blocked. Every airline a source names for an option is checked
  (`Quote::other_airlines`), in any case.
  - Travelpayouts gives stops and travel time for both ways, `airline` (one
    per ticket) and, in the link's `t=` parameter, the carrier of the first
    flight (`airline` W4 with an easyJet first flight in our sample): both
    are checked. A ticket with changes may still include an airline it does
    not name, such as the way back's. `direct=true` is sent when the trip
    wants direct flights only.
  - Ryanair sells direct flights only, so its fares have 0 stops and pass
    every stop filter, and its airline is always FR. Its times are local and
    carry no zone, so a fare's travel time is not known. On the same
    airports the zone difference cancels over the two ways: clock time out
    plus clock time back is the real total. A pair's travel time each way
    is estimated as half of that plus 60 minutes (winds, a clock change
    between the two dates), and the pair passes when the estimate is within
    the limit. The estimate errs toward leaving a pair out only while the
    two ways differ by less than two hours (half the difference is within
    the margin); further apart, the longer way can be over the limit and
    pass. Returns are paired within it, so a departure gets the cheapest
    return that passes.
  - SerpApi is sent `stops`, `max_duration` (flight searches),
    `exclude_airlines` and, in flight searches, `adults`, and vouches for
    them: its answer describes the way out only, so the way back, and the
    calendar's days, pass on Google's word. Its calendar picks the stay
    nearest the middle of the range that lands on the trip's weekdays. The
    calendar cannot take a travel time, so with one set, one calendar
    search only chooses the dates (`Request::dates_only`, its prices are
    not kept, its answer is reused as long as SerpApi's prices last) and
    flight searches price them, within the source's searches per check
    (`run::gather`). The calendar is only sent when the caps leave every
    search the path needs; otherwise SerpApi is skipped for the cap. Dates
    alone do not make an answer: a path cut short by a cap reports it. Filters are part of the cache key, after the
    old key, so trips without filters share the cache as before.
- **Blocked airlines** (`trips/blocked/`): when what the account leaves out
  changes (its own list or a safety list turned on or off; blocking an
  airline a list already leaves out changes nothing), every trip
  of the account that is not over restarts, in one transaction, with the reset of a
  new search (`store::start_over`). The stored choice is read in it too, so
  the list and the safety lists changed at the same moment are both kept.
  Unpaused trips are due at once through
  the checker's schedule; the account's immediate checks ("Check now") are
  not spent. It is quiet: `trips.quiet_restart` is set on trips that had a
  price, and the first price after it records no alert (later lows do). The
  flag is cleared by the first price saved or by an edit of the trip's
  search. A blocked code a release drops from `data/airlines.tsv` stays
  valid in that account's list, answered without a name.
- **Safety lists** (`safety_lists/`): official lists of airlines banned
  on safety grounds, one row each in the `safety_lists` table (date, sheet
  counts, airlines as JSON: IATA code, name as the list prints it, state).
  A new database starts from the copy bundled as
  `data/safety-lists/<id>.tsv`; a newer release's copy replaces an older
  stored list. A background task (`refresh.rs`) reads the official page and
  Excel file every `SAFETY_LIST_REFRESH_DAYS`; nothing of it reaches the
  table except through `validate.rs`, which returns a checked list or the
  check that failed (`Rejection`). A rejected refresh leaves the list as it
  was and records `failed_at` and `failure`; the API shows `failingSince`.
  The checker reads the listed codes in `next_due`, so a refreshed list
  applies from each trip's next check. A list that adds airlines (a
  refresh, or a newer bundled copy at start: both go through
  `store::replace`) makes, in the same transaction, the trips of accounts
  with the list on that have one of them in `price_history.airline` (the
  airline of each check's best option) or in `trip_options` forget them
  (`trips::forget_airlines`): their options go, the lowest price becomes
  the lowest of the history not set by them (none left: a quiet start),
  and no history point is ever deleted. A history row whose source named
  no airline, and a lowest price whose points were pruned, have no airline
  to trace, so for those only the kept options tell. An airline that leaves
  the list changes nothing. The refresh records
  `attempted_at` before downloading, so one that ends the process is not
  repeated at every start. Only the EU Air
  Safety List (Annex A, airlines banned outright) for now. A list is turned
  on per account (`users.safety_lists`, keys joined by commas), every list
  from the start. A new list is a seed file, a variant of
  `SafetyListId` with its two `match` arms and an `Official` (page, sheet,
  header texts, landmarks), and its EN and IT names in the web catalogs. Limits: an airline without an IATA code never shows up in
  prices, so it is not needed; a country banned as a whole can have
  airlines the list does not name; and a ticket with changes can include an
  airline its source does not name.
  `GET /api/airlines` lists the airlines to choose from, cached a day with
  an ETag, since the list changes only with a release.
- **Passengers** (`passengers`, 1 to 9, default 1) are not part of the search:
  prices stay per person everywhere, and the count multiplies at the edge.
  The web app shows the total, and an alert for more than one adds a line
  ("€120 per person, about €360 for 3 passengers"). SerpApi flight searches
  are asked with `adults` and their price divided by them, rounded up, so a
  total is never understated; the other sources, and SerpApi's calendar,
  price one adult, so the total is an estimate.

### Price checker

One tokio task, started with the server when a price source is configured.
It runs one check at a time, so a trip is never checked twice at once and the
source sees one caller; requests never check prices themselves.

- **Schedule**: each trip has a `next_check_at` in the database, so the
  checker carries on after a restart. It takes the unpaused trip that is due
  first, checks it, and sleeps until the next one is due (an hour at most). A
  trip that is over (no stay of the shortest length can still leave) is never
  due. A new trip, a changed search and "check now" make a trip due when the
  account has an immediate check left, and wake the checker. A changed search
  without one waits its interval, also when the trip was due. Any other edit
  keeps the next check, brought closer when the interval is shorter: a resumed
  trip is due at once only if its next check passed while it was paused.
- **Success**: the check's quotes are merged into the trip's options, because
  sources are sparse (a date missing from one answer is often back in the
  next). Options are kept one per source, route and departure day, since a
  source answers with the cheapest itinerary per day: a day returned replaces
  that source's option for it, whatever its return date. The others stay
  until their source's validity ends (`expires_at`, from our fetch time);
  departures that have passed are dropped; the `CHEAPEST_OPTIONS` cheapest
  routes and days remain, with every source's option for them. Reads show
  one option per route and day, the cheapest; at the same price the newer
  observation, then the fresher source. The alert's query orders the same
  way, so the alert and the trip name the same option. One history point records the best price (the newest 1000 are
  kept), and the next check is one interval later plus up to 5% jitter. The
  trip keeps its lowest price since the search last changed
  (`lowest_price`); the check returns it with the new best, and a new low
  from any source records one alert in the same transaction (see Alerts).
  What each source did is saved in `trip_sources` in the same transaction
  as the prices (with when it was last asked, for its per-trip interval),
  so a source with a quota is never marked asked without its prices, and
  shown on the trip. A changed search hides the reports and keeps the times;
  a search changed during the check drops its prices but still saves when
  each source was asked, since its calls were spent. A check that asked no
  source clears the report.
- **Sources are not the search**: changing a trip's sources keeps its
  options, history, lowest price and pending alerts (the alerts trigger does
  not look at `sources`); options of a source no longer asked expire on
  their own.
- **Failure**: the options stay, the error kind is recorded on the trip, and
  the next try is 15 minutes later, doubling with each failure in a row up to
  the interval. A panic inside a check is caught, logged as an error and
  recorded as an `internal` failure; the checker goes on. So is a check
  that the database refuses to save. The trips after it get their turn at
  once.
- **Changes during a check**: each trip has a search revision, bumped when its
  airports, dates, stay, currency or filters change, or its owner's blocked
  airlines do. A check whose trip changed or was deleted meanwhile is not
  saved and sends nothing. A trip paused meanwhile keeps the prices, which
  may have cost a search, but no alert is sent for them, also not after it is
  resumed: they are on the trip, and the next alert is for a lower price.
  Trip ids are never given again (`AUTOINCREMENT`), so a check cannot save
  into a newer trip. An interval
  changed meanwhile already plans the next check.
- **Shutdown**: on SIGTERM the checker stops with the HTTP server. A check
  cut short is not saved and runs again at the next start. Open requests get
  5 seconds to finish (`GRACE` in `server.rs`), then they are cut, since
  Docker kills the container after 10. `main` ends the process itself, so a
  name lookup that hangs does not keep it up.
- **Time**: trip dates are calendar dates without a time zone; the checker
  works in UTC. A trip's past days are dropped from the query. Sources give
  departure and return as local wall times, so a flight's date is the date
  as written. Reads never show an option whose
  departure day has passed.
- **Money**: prices are integers in minor units (cents) with their currency.

### Alerts

- **Rule** (`alerts::kind`): a check whose best price is lower than the
  trip's `lowest_price` records a `new_low`; the first check that finds a
  price (no `lowest_price`) records a `first_price`. Equal or higher prices
  record nothing. `lowest_price` is reset when the search changes, currency
  included, so prices in two currencies are never compared. A trip with
  `new_low_alerts` off records neither (its lowest price still moves).
- **Recorded once**: the alert row is written in the transaction that saves
  the check's prices and moves `lowest_price`. A check that is not saved
  records no alert, and a saved one cannot record it twice: the next check
  compares with the new low. Rows are only written when the server has an
  Apprise and the owner has notification URLs, so a backlog never builds up.
  The row copies the option (route, dates, way back, price, airline, stops,
  booking links), so a later check changing the options does not change the
  message. Two separate tickets get a line with each ticket's price. The
  message ends with one link: the trip page with `PUBLIC_URL`, else the
  booking link, one per ticket (a few hundred characters, too long for a
  phone notification when there is a better one).
  A new alert deletes the trip's undelivered ones (they are out of date),
  and a trigger deletes them when the search changes.
- **Delivery** (`alerts/deliver.rs`, the round itself in `alerts/round.rs`,
  shared with the digest): a task of its own (`alerts/sender.rs`), so
  sending never holds up a check. The checker wakes it after each check, and
  it sleeps no longer than the next retry. The accounts' alerts go out side
  by side and one account's one after another, for 10 seconds a round; the
  rest wait for the next. So slow URLs of one account delay another's alert
  by 40 seconds at most (a round and one call's timeout). One `POST
  /notify` per URL (stateless: the URL, title and plain text body go with
  the call; redirects are not followed; 30 s timeout, as Apprise's email
  plugin alone waits 15 s to connect). Per URL, because with
  several Apprise fails the whole call when one service fails, so a retry
  would repeat the message to the others. The row keeps the SHA-256 of each
  URL that is done (`done_urls`), never the URL, and a retry goes only to
  the rest. An alert's URLs are called at once, so a slow one delays no
  other. A `400` (Apprise cannot use the URL) ends that URL at
  once and the alert as failed. Other failures are retried after as long as the alert
  is old (1, 2, 4... minutes, at most an hour). Once it is a day old it is
  out of date and not sent any more, even if the server was off all day:
  `failed_at` and `last_error` record it and Settings shows it
  (`lastFailure`) until the URLs are saved or a test reaches every one.
  Alert ids are never given again (`AUTOINCREMENT`), so a delivery under way
  cannot mark the alert that replaced its own as sent. Delivery is at
  least once per URL: if the server stops after Apprise delivered but before
  the row is saved, that URL gets the message again; a missed low is worse
  than a duplicate. Sent and given up rows are deleted after 30 days.
- **Messages** (`alerts/message.rs`, `en.rs`, `it.rs`): every text is a
  method of the `Texts` trait, so a language missing one fails to compile.
  Money and dates are formatted in `format.rs` with the same rules as the
  browser's `Intl` (tests compare with its output): `€1,234.50` and `Sat,
  Jan 23, 2027` in English, `1234,50 €` and `sab 23 gen 2027` in Italian.
  The account's locale picks the language.
- **Notification URLs** are stored in `users.apprise_urls`, one per line,
  never logged and only answered masked (scheme and 6 hex digits of the
  hash). `alerts/urls.rs` checks their shape,
  keeps each once (one with a slash at its end is the same one), caps them
  at 10 and refuses the generic webhook schemes.

### What each trip sends

- Two columns on `trips`, `new_low_alerts` and `weekly_digest`, always a
  real value. The same two on `users` are only what a new trip starts with:
  the insert takes them when the request leaves the fields out
  (`COALESCE` in `trips/store.rs`), and nothing copies them later. Neither
  is part of the search, so changing one never starts it over.

### Weekly summary (`alerts/digest`)

- **When** (`alerts/digest/schedule.rs`): one weekday and hour for every
  account (`DIGEST_WEEKDAY`, `DIGEST_HOUR`) in the server's time zone. `TZ`
  is read at start by [jiff](https://github.com/BurntSushi/jiff), as a zone
  name from its bundled database (never the system's, so every host keeps
  the same rules) or a POSIX TZ string; one it cannot read stops the server.
  A skipped hour comes at the end of the gap, a repeated one at the first.
  Every function takes `now`; the sender passes the clock, the tests a
  fixed time.
- **Recorded once** (`alerts/digest/mod.rs`, `store.rs`): at each step the
  sender asks whether a summary time passed less than a day ago. If one
  did, each account with notification URLs, and without a
  digest whose time is less than six days before, gets a `digests` row with
  the message text, written before anything is sent. That row is the week's
  digest whatever becomes of it, so a restart, a retry or a weekday changed
  to a later one never sends a second one that week. Six days, not seven,
  because summer time moves the hour. An account without an active trip
  that has `weekly_digest` on gets no row and is looked at again until the
  day is over.
- **Text** (`alerts/digest/summary.rs`, `alerts/message.rs`): the active
  trips with `weekly_digest` on (not paused, not over, the checker's SQL
  rule with the given day),
  each with its cheapest option as the trip page shows it
  (`trips::best_prices`), the price history's last point at or before seven
  days ago, and `lowest_price`. It only reads stored data: no check, no
  search. The texts are `Texts` methods like the alerts', so both languages
  have each one.
- **Delivery** (`alerts/digest/deliver.rs`): the same rounds as alerts
  (`alerts/round.rs`), every account's side by side: per URL hashes in
  `done_urls`, retries for a day, `failed_at` and `last_error` when given up, shown as
  `lastFailure`. Saving the URLs or a delivered test clears that by
  setting `last_error` to NULL, keeping the row (deleting it would let the
  week's summary be recorded again). A summary whose owner removed the URLs
  before it went out ends the same way. Rows are deleted
  30 days after they end. As with alerts, a crash after Apprise took a
  summary but before the row was saved sends it again to that URL after the
  restart.
- **Send it now** (`POST /api/me/notifications/digest`): builds the same
  message at the moment and sends it like the test message, sharing its
  limit per account; nothing is recorded.

## Airport data (`data/airports.json`)

One file serves both sides. The server embeds it at compile time and parses
it once at startup (a broken file stops the server), for checking airport
codes. The web app imports it as its own hashed chunk,
loaded the first time an airport picker opens and cached for a year; search
and "nearest airports" run in the browser, so typing sends no requests and
the position never leaves it. Sources and refresh:
[development.md](development.md#airport-data).

## Airline names (`data/airlines.tsv`)

The server embeds the file at compile time and reads it the
first time a name is needed; it is sorted by code, so a lookup is a binary
search. The web app gets it from `GET /api/airlines` for choosing blocked
airlines; blocked codes must be in it. Each option in the API
carries `airline` (the IATA code) and `airlineName` (null when the code is
missing or not in the file); the web app shows the name, or the code without
one. Alerts write the name alone ("Wizz Air Malta, out direct") or, without
one, the code ("Airline W4"). Sources and refresh:
[development.md](development.md#airline-names).

## Web app (`web/`)

React with React Router in data mode, built by Vite into static files with
`.br` and `.gz` copies beside them. The server sends the precompressed copy
the browser accepts.

Server data lives in TanStack Query, one module per resource. For trips,
`features/trips/queries.ts` holds the query keys and the reads; route loaders
start a page's reads while its code downloads, without waiting for them, so
the page paints its skeleton or cached data at once. A trip opened from the
list shows the list's entry until its own answer arrives. Writes stop reads
in flight, then put the server's answer into both the list and the trip, so
the two never disagree; a `404` (a trip deleted elsewhere) takes it out of
both. Refusals (`4xx`) are never retried. While a trip's check is due the app
reads it again after 5 seconds, then less often the longer the check is late,
up to once a minute; otherwise it reads it when its next check is due and
when the window gets the focus back. The browser keeps no
answer (`cache: "no-store"` in `src/api`): on Back, or in a tab it restores,
it would show what it stored without asking, also to the next person. So the
app's own reads are always answered whole. Only the list of airlines, the same
for everyone, is kept for its day.
Like every other address, `/` asks for its
page's data and code, the trips', while the guard asks who it is; signed out,
the server refuses them. Relative times ("checked 5 minutes ago")
come from one clock that ticks every half minute.

A save changes only what the person changed, since the same account is open
on other devices and in agents. The settings send the one box, airline or
list that was pressed. Edit trip keeps the values it started with and sends
the fields that differ from them (`features/trips/tripChanges.ts`): a field
the person did not touch is never written back, whether the form opened from
an old copy in the cache or the trip changed later. The two ends of the
travel window are one field. A trip read again meanwhile does not move what
is on screen. Add trip leaves a notification choice to the server's default
unless it was changed. Lists of airports, airlines and safety lists go as
items to add and to remove, which the server puts into the list it has in
the same transaction (`trips/list_change.rs`), for every client.

Weekdays and price sources go whole: when two devices change the same one of
these lists, the last save replaces the other. They are small fixed sets,
and an empty one means any day or the usual sources, so removals from two
sides could add up to a search nobody asked for. The same can happen to the
airports an open jaw lands at: when two devices each remove one of the last
two, none is left, and the way back lands at the origins.

When the changes of two sides do not fit together the server refuses the
save by the trip's rules. The trip is then read again, and once that shows
that it changed elsewhere the form says so: opened again, it starts from the
trip as it is. A refusal that no field on screen can show is said above the
buttons at once. Saving the settings also stops reads in flight before the
answer is stored.

After a save that opens another page, `useGoOn` (beside the shell) goes there
only if the person is still on the form's page and not on the way to another
one: a late answer never takes them away from what they do next.

A page's heading (`ui/PageTitle`) also names its tab and its place in the
history. After a navigation the focus moves to the page (`app/shell/Shell`),
as it does when the button that was pressed goes away with a failed read
(`ui/LoadError`) or a deleted trip. A new page starts at its top, and back
returns to where one was (React Router's `ScrollRestoration`, which keeps
each place under the key of its history entry: `app/router.tsx` gives one to
a page opened by its address).

The app starts from three files (`codeSplitting` in `vite.config.ts`): the
entry, `vendor` with the libraries, and `app` with our own code. MapLibre is
a file of its own, `maplibre`. The trip form, the chart, Explore and the
airport list load only with the pages that use them, and the date range
calendar only when its popover is about to open. `trimReactAria`
(`web/build`) leaves out of React Aria the texts of the languages the app
does not have and every calendar but the Gregorian one, so a new language
goes into `REACT_ARIA_LOCALES` too, and one with another calendar needs that
calendar back.

The Trips page shows every trip as great-circle arcs on a globe
(`ui/Globe`, MapLibre GL in globe projection) beside the list, or above it
on a phone. `ui/GlobeLayout` places it for both pages that have one,
Trips and Explore: the keyboard follows the screen, so on a phone the
page's header (with Explore's search form), the globe and the content
come in that order, and on a wide screen the header and the content
come first and the canvas and its credits last (the globe's
element moves in the page when the width crosses 900 px, without being
drawn again). The globe takes arcs and
labelled markers, each with a string id, highlights an id and reports
which arc or marker was chosen or pointed at; it knows nothing about trips. The list
paints first next to a CSS disc. Once the browser is idle, MapLibre and its
CSS (`ui/Globe/map.ts`) load as one chunk, MapLibre's worker as a file of
its own, and the airport list, only when there are trips to place; the map
fades in once it has drawn its content. Its style, tiles and fonts come
from OpenFreeMap (`positron` in light mode, `dark` in dark mode), straight
from the browser. The content security policy allows that host only, and the
worker follows the policy that came with its own file, which browsers keep for
a year: another host needs a change in both places and a new name for that
file. `ui/Globe/style.ts` rewrites every style MapLibre loads
(`transformStyle`): place names in the app's language, else in Latin
letters, on one line; our arcs and markers in the colours of the design
tokens. Marker labels that would overlap are left out, the marker's
`rank` deciding which one shows (the lowest; Explore ranks the cheapest
first); the dot stays, and zooming in brings the label back. A theme or language switch loads the other style through the same
transform, so the globe keeps drawing until the new one is in; when that
style cannot be downloaded, the old one stays and the switch is logged as
a warning. Without
WebGL 2, or when the first style cannot be loaded, the disc stays and nothing
else changes; a missing tile or font only leaves a gap. Hovering or
focusing a trip in the list lights up its arcs, and clicking an arc opens
the trip; the list stays the way to reach a trip from the keyboard. The
canvas is a labelled stop in the tab order, where the arrow keys turn the
globe. Until someone moves the globe, the camera frames its content,
without animation: when the globe is created, each time the content
changes (another Explore search) and when its box is resized. Once
someone has moved it, by mouse, touch or keyboard, it never moves by
itself again. A mouse drags it; the wheel zooms it with Ctrl (Cmd on a Mac), and
on a touch screen it takes two fingers, so one finger scrolls the page.

Explore (`features/explore/`) asks `GET /api/explore` for the cheapest
round trip per destination and shows the answer twice: as a ranked list,
the way to every destination by keyboard and screen reader, and as
markers on the globe labelled with their price. The address holds the
search (`/explore?from=MXP,LIN&month=2027-02&stay=5-7&price=150&direct=1`,
read and written with React Router's search params), so back and forward
step through searches and a search can be bookmarked; a part that is
missing takes its default (the most recent trip's airports, next month,
5 to 7 days, any price) and a part that cannot be used (a month that is
over, a stay out of range) also does, with a note saying so. Only the month
that has just ended becomes the current one, without a note: the page may
have been open since. Answers are
cached by TanStack Query by their search for ten minutes (the server
reuses Travelpayouts' for an hour); a new search keeps the last results
on screen, dimmed, until its own arrive. The number fields search once
they have settled (700 ms after the last arrow step, Enter or leaving
the field), so a burst of steps is one search and one history entry;
changes still settling belong to the address they were made at, so
back or forward drops them, and so does going to another page, and
"Track this trip" searches them first.
Removing every airport is a search with no airports, not a bad address. A `503` (no answer, or the source held) or a `429` (the
account's searches of the hour are used up) is not retried, says when to
try again from `Retry-After`, and its Try again button waits until then;
without Travelpayouts on the server, Explore says so and links the
configuration docs, asking nothing. Choosing a destination shows its
fare (the trip page's option row) and a button that opens Add trip
filled in: the search's airports, that destination, a window from the
month's first day (or today) to the month's last day plus the longest
stay, the stay, and direct only as no stops. The values travel in the
navigation's state, so nothing is saved until the person saves the form,
and Cancel steps back in history to the search. The note above the list
says what the numbers are: fares other travellers found over the last
days, as Travelpayouts had them when the server asked (the oldest of
those times), said once for the whole list.

Prices are in minor units as the server stores them: 1 per yen or won, 100
per unit of any other currency. The form checks the server's rules with the
limits `GET /api/server` publishes, and words problems by the server's own
codes, so a refusal (`422` with `errors`, or a `409`/`429` with a `code`) is
shown in the user's language next to the field it is about. A number out of
range stays as typed, and an airport typed but not picked stays in its box:
Save says so instead of changing or dropping them. In Explore, which
searches without a Save, the number fields move to the nearest number
allowed. A refused Check now says when it will be possible, from
`Retry-After`.

Price sources (`features/sources/`) are named and worded from the values
the API sends; a value this build does not know (a source, outcome, skip
reason or failure added by a newer server) gets a neutral text, so an older
web app keeps working against a newer server. The trip page shows what each
source did in the last check only when the server has, or the trip asked,
more than one source; the form offers the choice on a server with more
than one, or for a trip with a list of its own (so it can go back to the
default). Its checkboxes are native inputs, so the form carries no
checkbox script.

A trip's filters (`features/trips/filters.ts`) are in a Filters section of
the form, a native `details` that is closed while nothing is set. The same
one line summary ("Direct only, up to 6 hr, leave Fri or Sat, 2
passengers") heads that section and the trip page. Weekdays follow the
locale's week, as the calendar does (Sunday first in English, Monday in
Italian); a day this build does not know is worded neutrally and kept on
save. The week's first day comes from `Intl.Locale` week info, or from
a small table of regions where the browser has none. Travel time is
entered in hours within the server's bounds. An edit
that changes a filter says that saving starts the search over. Prices stay
per person: with more than one passenger the trip page adds about what the
party pays, always as an estimate, because an option does not say whether
its source priced the whole party (only SerpApi flight searches do), and
the trip list says "per person". Settings lists the blocked airlines as
chips; under the search box the matching airlines (name or code, case and
accents aside, at most 8) are buttons, announced as they change, and Enter
takes the only match. `GET /api/airlines` is read when the box is first
used and kept for the session.

Trip types (`features/trips/tripTypes.ts`, `legs.ts`) are a property of the
one trip form: a React Aria radio group at the top chooses round trip, one
way or "out to one city, back from another"; on a server where only SerpApi is
configured, that last choice says up front, in the refusal's words, that
no source prices it. The form keeps everything
typed, so switching back brings it back, but shows, checks and sends only
what the type takes (`forType`): a one-way has no stay fields and no
"Come back on", may leave on a single day, and is sent with its stays
`null` and no return days; an open jaw gets "Back from" and "Back to"
pickers, "Back to" showing the origins until other airports are picked,
and is sent without landing airports when they are the origins, so it
follows them. Any other type sends empty return airports. Changing an
edited trip's type says, as it happens, that saving starts its prices and
history over. The trip page draws each way from the option itself
(`optionLegs`: no way back for a one-way, an open jaw's from its own
airports with its own airline); an option of two tickets shows what each
costs and a link for each, named for the ticket it books. With no price,
the page says which half of the trip the last check found, from the
sources' `faresOut` and `faresBack`, when they agree; a trip no source
prices says so, with what to do. On the globe an open jaw's way back is
more arcs under the trip's id, so both ways light up and open together.

Accounts on the screens. An invite link is `/invite#<token>`: the invite
page's loader (`features/auth/invite.ts`) first moves the token from the
fragment into memory, signed in or not, replaces the history entry with the
bare `/invite` and loads that again, so the token does not stay in the
address bar or the history, and is in no request but the accept call. A
reload loses it, and the page then asks to open the link again. Someone
signed in is told that the invite is for a new account and can sign out to
use it. A second link opened in the same tab changes only the fragment, for
which the router runs no loader, so the page asks for it. The server answers
`401` to a wrong, used, expired or revoked invite alike, and the page says
it does not work. The server's refusals of a username (`409 username_taken`,
a `422` on `username`) show on the username field.

Passkeys use the browser's own WebAuthn API: `lib/webauthn` converts the
server's JSON options with
`PublicKeyCredential.parseCreationOptionsFromJSON` and
`parseRequestOptionsFromJSON` and answers with the credential's `toJSON()`,
with a small base64url fallback for browsers without them, and treats a
closed prompt as nothing happening. It is a chunk of its own that talks to
no server, loaded when a passkey ceremony starts. The sign-in page shows
"Sign in with a passkey" when `GET /api/auth/status` has `passkeys` and the
browser has WebAuthn; where the browser supports conditional mediation, the
page also starts a request with `mediation: "conditional"` (the server's
options leave it out), so the browser suggests passkeys in the username
field (`autocomplete="username webauthn"`). The server forgets a sign-in it
started after 5 minutes, so the page renews that request every 4
(`features/auth/keepOffering.ts`) and starts a new one after one failed: at
once when a person had tried it, after half a minute when the browser refused
to open it or the server did not start it. The button takes it back before it
opens its own prompt. Settings lists the account's passkeys in a chunk of its
own, with adding (when the server and the browser can), renaming and removing,
and says why when the server has no public HTTPS address. A browser refuses
passkeys at any other address than `PUBLIC_URL`'s, and the page then says that.

API keys (`features/settings/components/ApiKeysSection`) are a chunk of
their own in Settings: the list, a form that makes one, and what an agent
needs to connect (`mcpUrl`, or the page's own origin without it). A new
key's secret is only in the answer that made it, which the form holds until
the person is done with it, makes another, the key is revoked (here or
elsewhere) or the page is left; the list is kept without it. A read of the
list that started before the key was made is dropped, or it would hide the
key. The list is read again however the call ends, unless the session is gone:
when the answer got lost, the key may exist, and the form says so until that
key is revoked or another is asked for. When the session ends, the page waits
behind sign-in, where anyone at the browser can look into it with the
developer tools, and React keeps what a component drew before. So the section
then puts a new form in the old one's place (its `key`), and a key on screen
or on its way goes with the old one. What was typed and the new key's id, never
its secret, are the section's (`Making` in `features/settings/apiKeys.ts`): back
again, the person goes on typing, and is told to revoke that key if they have
no copy.

Settings shows the server's parts (the price sources and their use, the
safety lists' refresh, the way to People) only to the admin
(`features/settings/sections.ts`); the sources section is a chunk of its own
for that reason. A chunk that does not download fails in its own section,
not the page (`LazySection`). People (`/settings/people`,
`features/people/`) is the admin's: a route loader sends anyone else to
Settings. It lists the accounts, removes any but the admin's own after a
confirmation, and makes invites: the link is shown once, built from the
page's own origin, with a copy button where the clipboard works (a secure
context), until the invite is used, revoked or followed by a new one, and
the answer that holds the token is dropped when the page is left. In these
lists (`ui/Rows`) the focus moves to the next row when the person removes one,
or to the heading (for API keys to the New key button, as a key's only
button revokes it), and a status line (`ui/Status`) says what happened, also
when a revoked invite turns out to be gone already. A row that went for
another reason leaves the focus alone.

The session belongs to the browser, so another tab can change it while a
page is open (`app/session/watch.ts`). A tab where someone signs in or out
tells the others (`BroadcastChannel`), and each page names the account it
shows in an `x-account-id` header on every call, which the server refuses
with `401` when someone else is signed in: no page reads or changes another
person's things, even when no tab told it. A page never asks again who is
signed in (`staleTime: "static"`): it would forget whose answers it holds. Signing out, here or in another
tab, and a change of account open a new page (`startOver`), so nothing of the
earlier person stays: no cached answer, no save still running, nothing typed.
While someone signs out, the page reads nothing new.
The sign-in page then says that another tab signed out, or who signed in
there. Until someone signs in, no page reads anything (`enabled` in
`app/queryClient.ts`). Route loaders are the exception: when the app is
opened at a page's address, they start its reads beside the question who is
signed in, so that a signed-in person does not wait for one after the other.
Signed out, those few reads are answered `401` and sign-in opens. A session that ends while a page is open (a `401`)
puts sign-in in place of the page, with the reason, and keeps the page behind
it, hidden (`Activity` in `app/shell/Shell`): the same person signs in and
goes on with what they had typed, anyone else gets a new page. A save answered
meanwhile leads on once the same person is back. A link opened
signed out opens after sign-in (`linkedPage` in `app/session/guard.ts`). An
address reached with Back or a reload does not: it may be the last person's.

Calls that fail: the client (`src/api`) gives up on an answer after 25
seconds, except when notifications are sent, which may take longer. Offline,
a call fails at once and is never sent later, and every error adds that the
device is offline (`ui/FormError`). A read that fails keeps what was on
screen; Trips and Explore also say that it could not be refreshed. When a
save gets no answer the server may have done it all the same. So Add trip
sends a key (`Idempotency-Key`), the same one when an unchanged form is saved
again, and the server answers with the trip it made (`MadeTrips`, in memory
for an hour, the last 100 keys of each account; a restart forgets it). A trip deleted since is made again. An invite tried again signs in to the
account the first try made.

Caching: hashed files under `/assets` are cached for a year as immutable.
`index.html`, for every other path, is asked for again on every load
(`no-cache`) and sent whole, about 1 KB, so a new deploy shows up on the next
page load. It carries no date: after going back to an older release a browser
would be told that its newer page is still good. A tab left open across a
release asks for page files the server no longer has; `app/loadPage.ts` then
loads the wanted address in full, once, while the server answers and after
any save still on its way (`shell/FullLoad`). What is typed in a form stays
until the person leaves its page. A page that does not load right after a
full load shows the error page, never another reload. Only pages are covered:
a part inside one (the form's calendar, the passkeys and price sources in
Settings, the other language) fails on its own, as when offline, until the
page is loaded again.

Formatters (`lib/format`) are made once per locale and options: making one
costs far more than using it, and a trip's page formats a date and a price
for every check it shows. A date formatter keeps the time zone it was made
in, so they are made in UTC and given the device's clock time, which stays
right when the device changes zone.

After a release people download the files whose names changed. A file's name
carries a hash of its content, which includes the names of the files it
imports, so one change can rename many. `app` holds the names of all lazy
pages, and they all import it: any change in our code renames `app` and every
page, about 21 KB for Trips and 112 KB for somebody who opens Trips, a trip,
its form, Settings and Explore. That is the cost of `app`; it exists because
one file compresses better than the many small ones the bundler makes by
default, which makes the first visit smaller. `vendor` and `maplibre` hold
only the parts of the libraries that our code uses and import nothing of
ours, so they stay cached until a library changes or our code uses another
part of one. After a release that renames `vendor`, people download more than
they would without these files: about 132 KB for Trips (96 without) and
261 KB for all five pages (144 without). After one that changes a line of our
own code, Trips takes less: 21 KB (66 without). `pnpm check:release` fails
when a one-line change in our code renames the libraries' files.

## Container image

Built only in CI from the `Dockerfile`: a Node stage builds `web/dist`, a Rust
stage (cargo-chef, so dependencies are cached as their own layer) builds
`fpt`, and both are copied with the `LICENSE` file into a distroless image
that runs as a non-root user. Both build stages read `data/`. The image's healthcheck runs `fpt healthcheck`.
`compose.yaml` runs it read-only; it writes only to `/data` and `/tmp`.
