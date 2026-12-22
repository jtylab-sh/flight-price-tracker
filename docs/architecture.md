# Architecture

One container runs one Rust binary, `fpt`. It serves the JSON API under
`/api` and the built web app for every other path, and keeps its data in one
SQLite file on the `/data` volume.

```
browser ──> fpt (port 8080) ──> SQLite file (/data/fpt.db)
                 └── price checker ──> Travelpayouts API
                        └── alerts ──> Apprise API (sidecar) ──> ntfy, email, ...
```

## Server (`server/`)

- **HTTP**: axum. `http::app` builds the whole router: the API from
  `http/api.rs`, the web app from `http/static_files.rs`, then the shared
  layers (security headers, request id, tracing).
- **API description**: handlers are annotated with utoipa. The same router
  produces the OpenAPI description, so it cannot drift from the code. It is
  committed as `docs/openapi.json`.
- **Database**: SQLite through sqlx, in WAL mode. Plain SQL migrations in
  `server/migrations` are embedded in the binary and applied at startup.
- **Config**: one clap struct (`config.rs`) read from the environment.
- **Logs**: `tracing`, set up once in `telemetry.rs`, written to stderr.
- **Errors**: one `AppError` type, answered as `application/problem+json`,
  with stable codes for the web app to word (`error/codes.rs`).
- **Accounts** (`auth/`): argon2id passwords, sessions in SQLite (only a
  hash of each token is stored), a `CurrentUser` extractor for endpoints that
  need an account, a per-username sign-in throttle and a cross-origin check
  on writes (`http/csrf.rs`). The first account is created with a one-time
  setup code from the log.
- **Trips** (`trips/`): the trips API, its validation and queries. Every
  query takes the user id, and another user's trip answers 404. Reads send a
  weak ETag (`http/etag.rs`) and answer `304` to `If-None-Match`.
- **Price sources** (`providers/`): each source implements the `Provider`
  trait: its capabilities (the gap between calls, how long an answer stays
  fresh), `plan` (a query becomes requests, each with a stable cache key) and
  `fetch` (one request). The `Engine` around a provider owns the rest: the
  request cache in SQLite (`price_cache`; trips asking the same thing share a
  call), pacing (one call at a time, and none before a `Retry-After` the
  source sent, whichever trip it came from), retries of rate limits and
  server errors, counting calls, and filtering quotes to the query's window
  and stay range. A request the source refuses or answers badly gives no
  quotes; a query fails only when all its requests did, or on a failure that
  hits every request (source down, rate limited, token refused). Nothing
  outside `providers/` knows which source answered. The one source today is
  Travelpayouts: one `grouped_prices` call per origin, destination and
  departure month, without following redirects (they would carry the token
  elsewhere) and reading at most 1 MiB of answer. An entry it cannot read is
  skipped with a warning; an answer with entries but none readable counts as
  a bad answer, so a change in the source's format shows as failed checks.
- **Limits** (`trips/`): at most 50 trips per account, a new search must
  start within 365 days, and 10 immediate checks (Check now, a new trip, a
  changed search) per account and hour, counted in `immediate_checks`. These
  bound the calls one account can cause. `GET /api/server` returns them with
  the validation limits, so the web app never hard-codes them.
- **Price checker** (`checker/`): see below.
- **Alerts** (`alerts/`): see below.

### Price checker

One tokio task, started with the server when a price source is configured.
It runs one check at a time, so a trip is never checked twice at once and the
source sees one caller; requests never check prices themselves.

- **Schedule**: each trip has a `next_check_at` in the database, so the
  checker carries on after a restart. It takes the unpaused trip that is due
  first, checks it, and sleeps until the next one is due (an hour at most). A
  trip that is over (no stay of the shortest length can still leave) is never
  due. A new trip, a changed search and "check now" make a trip due when the
  account has an immediate check left, and wake the checker. Any other edit
  keeps the next check, brought closer when the interval is shorter: a resumed
  trip is due at once only if its next check passed while it was paused.
- **Success**: the check's quotes are merged into the trip's options, because
  the source is sparse (a date missing from one answer is often back in the
  next). Options are kept one per route and departure day, since the source
  answers with the cheapest itinerary per day: a day returned replaces the
  option stored for it, whatever its return date. The others stay until 48
  hours after they were last seen (`observed_at`, our fetch time); departures
  that have passed are dropped; the `CHEAPEST_OPTIONS` cheapest remain. One
  history point records the best of them (the newest 1000 are kept), and the
  next check is one interval later plus up to 5% jitter. The trip keeps its
  lowest price since the search last changed (`lowest_price`); the check
  returns it with the new best, and a new low records an alert in the same
  transaction (see Alerts).
- **Failure**: the options stay, the error kind is recorded on the trip, and
  the next try is 15 minutes later, doubling with each failure in a row up to
  the interval. A panic inside a check is caught, logged as an error and
  recorded as an `internal` failure; the checker goes on.
- **Changes during a check**: each trip has a search revision, bumped when its
  airports, dates, stay or currency change. A check whose trip changed or was
  deleted meanwhile is not saved.
- **Shutdown**: on SIGTERM the checker stops with the HTTP server. A check
  cut short is not saved and runs again at the next start.
- **Time**: trip dates are calendar dates without a time zone; the checker
  works in UTC. A trip's past days are dropped from the query. The source
  gives departure and return as local wall times with their offset, so a
  flight's date is the date as written. Reads never show an option whose
  departure day has passed.
- **Money**: prices are integers in minor units (cents) with their currency.

### Alerts

- **Rule** (`alerts::kind`): a check whose best price is lower than the
  trip's `lowest_price` records a `new_low`; the first check that finds a
  price (no `lowest_price`) records a `first_price`. Equal or higher prices
  record nothing. `lowest_price` is reset when the search changes, currency
  included, so prices in two currencies are never compared.
- **Recorded once**: the alert row is written in the transaction that saves
  the check's prices and moves `lowest_price`. A check that is not saved
  records no alert, and a saved one cannot record it twice: the next check
  compares with the new low. Rows are only written when the server has an
  Apprise and the owner has notification URLs, so a backlog never builds up.
  The row copies the option (route, dates, price, airline, stops, booking
  link), so a later check changing the options does not change the message.
  The message ends with one link: the trip page with `PUBLIC_URL`, else the
  booking link (a few hundred characters, too long for a phone
  notification when there is a better one).
  A new alert deletes the trip's undelivered ones (they are out of date),
  and a trigger deletes them when the search changes.
- **Delivery** (`alerts/deliver.rs`): the checker loop sends due alerts
  before each check and sleeps no longer than the next retry. One `POST
  /notify` per URL (stateless: the URL, title and plain text body go with
  the call; redirects are not followed; 30 s timeout, as Apprise's email
  plugin alone waits 15 s to connect). Per URL, because with
  several Apprise fails the whole call when one service fails, so a retry
  would repeat the message to the others. The row keeps the SHA-256 of each
  URL that is done (`done_urls`), never the URL, and a retry goes only to
  the rest, the URLs whose last call failed (`failed_urls`, hashes too)
  after the others. A `400` (Apprise cannot use the URL) ends that URL at
  once and the alert as failed. Other failures are retried after as long as the alert
  is old (1, 2, 4... minutes, at most an hour) until it is a day old, then
  `failed_at` and `last_error` record it and Settings shows it
  (`lastFailure`) until the URLs are saved or a test reaches every one. A
  call that times out fails that URL only, and the round carries on: a slow
  URL holds the price checks up 30 s per alert. A round stops only when the
  sidecar refuses the connection (`unreachable`), so a stopped Apprise does
  not hold the checks up; the day still counts. Delivery is at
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
  caps them at 10 and refuses the generic webhook schemes.

## Airport data (`data/airports.json`)

One file serves both sides. The server embeds it at compile time and parses
it once at startup (a broken file stops the server), for checking airport
codes. The web app imports it as its own hashed chunk,
loaded the first time an airport picker opens and cached for a year; search
and "nearest airports" run in the browser, so typing sends no requests and
the position never leaves it. Sources and refresh:
[development.md](development.md#airport-data).

## Airline names (`data/airlines.tsv`)

Server only. The server embeds the file at compile time and reads it the
first time a name is needed; it is sorted by code, so a lookup is a binary
search. Each option in the API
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
when the window gets the focus back. Reads send the ETag of the last answer
and get 304 when nothing changed. Relative times ("checked 5 minutes ago")
come from one clock that ticks every half minute.

The trip form, the date picker, the chart and the airport list load only
with the pages that use them. Prices are in minor units as the server
stores them: 1 per yen or won, 100 per unit of any other currency. The form
checks the server's rules with the limits `GET /api/server` publishes, and words problems by the server's own
codes, so a refusal (`422` with `errors`, or a `409`/`429` with a `code`) is
shown in the user's language next to the field it is about. A refused Check
now says when it will be possible, from `Retry-After`.

Caching: hashed files under `/assets` are cached for a year as immutable.
`index.html` and other paths are revalidated on every load (`no-cache`,
`Last-Modified`), so a new deploy shows up on the next page load.

## Container image

Built only in CI from the `Dockerfile`: a Node stage builds `web/dist`, a Rust
stage (cargo-chef, so dependencies are cached as their own layer) builds
`fpt`, and both are copied with the `LICENSE` file into a distroless image
that runs as a non-root user. Both build stages read `data/`. The image's healthcheck runs `fpt healthcheck`.
`compose.yaml` runs it read-only; it writes only to `/data` and `/tmp`.
