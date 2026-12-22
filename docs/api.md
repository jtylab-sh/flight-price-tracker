# API

The HTTP API lives under `/api`. Its description is generated from the server
code (utoipa) and committed as [`openapi.json`](openapi.json) (OpenAPI 3.1).
CI fails when the committed file differs from what the server generates. A
running server also serves it at `/api/openapi.json`.

To read it, open `docs/openapi.json` in any OpenAPI viewer or editor.

## Conventions

- Errors are `application/problem+json` (RFC 9457) with `title`, `status` and
  `detail` (English, a fallback for people). The trips API adds stable codes
  for the web app to word in every language: a `422` for broken trip rules
  lists every one in `errors`, each `{ "field": "latestReturn", "code":
  "in_the_past" }`; a `409` or `429` has a `code`, such as `trip_over` or
  `checked_recently`. A `429` says in `Retry-After` how many seconds to wait.
- Request bodies refuse unknown fields (`422`), so a typo is never a change
  that silently does nothing; `null` is refused on fields that cannot be
  empty.
- Every response carries an `x-request-id` header. The same id is on the
  server's log lines for that request.
- API responses are `Cache-Control: private`. Reads that can be large or
  are polled (`GET /api/trips`, `GET /api/trips/{id}`, `GET /api/server`)
  send a weak `ETag` and answer `304 Not Modified` to a matching
  `If-None-Match`.
- JSON fields are camelCase. Dates are `YYYY-MM-DD` calendar dates; times are
  RFC 3339 in UTC. Prices are `{ "amount": 14200, "currency": "EUR" }`, the
  amount in minor units (cents).
- Sign-in sets a session cookie (`__Host-fpt_session` over HTTPS,
  `fpt_session` over plain HTTP; see [configuration.md](configuration.md)).
  Endpoints that need it say so with the `session` security scheme and answer
  `401` without a valid session.
- Requests that change something (`POST`, `PATCH`, `PUT`, `DELETE`) are
  refused with `403` when a browser sends them from another site's page
  (`Sec-Fetch-Site`, or `Origin` against `Host` and `PUBLIC_URL`).

## Endpoints today

| Method and path | What it does |
|---|---|
| `GET /api/health` | `200 {"status":"ok"}` when the server is up and the database answers. |
| `GET /api/openapi.json` | The OpenAPI description. |
| `GET /api/auth/status` | Whether the first account still has to be created, and who is signed in. |
| `POST /api/auth/setup` | Creates the admin account with the setup code from the log, and signs it in. |
| `POST /api/auth/login` | Signs in with username and password. |
| `POST /api/auth/logout` | Ends this browser's session. |
| `PATCH /api/me` | Changes the signed-in account's language. |
| `GET /api/trips` | The signed-in user's trips, each with its status, last and next check and best price. |
| `POST /api/trips` | Adds a trip (origins, destinations, window, stay range, optional name, currency and interval). It is checked right away while the account has immediate checks left this hour. `409 too_many_trips` at 50 trips. |
| `GET /api/trips/{id}` | One trip with its cheapest options that have not left yet, and its price history. |
| `PATCH /api/trips/{id}` | Changes a trip, pauses or resumes it. A new search drops its prices and is checked like a new trip; the order of the airports does not count. `409 trip_over` when resuming a trip that is over. |
| `DELETE /api/trips/{id}` | Deletes a trip and its prices. |
| `POST /api/trips/{id}/check` | Checks a trip as soon as the checker is free. `409` with `no_price_source`, `trip_over` or `trip_paused`; `429` with `checked_recently` (within an hour of the last check), `retry_scheduled` (failing, a retry is planned) or `hourly_checks_used`. |
| `GET /api/server` | The default and allowed check intervals, the default and allowed currencies, how many cheapest options trips keep, whether a price source is configured, and every limit the trip form needs. |

### Trip rules

Every limit below is also in `GET /api/server`. A `422` names each broken
rule as `field` and `code`:

| Rule | `field` | `code` |
|---|---|---|
| At least one origin and one destination | `origins`, `destinations` | `required` |
| Known airports (IATA codes, any case) | `origins`, `destinations` | `unknown_airport` |
| No airport on both sides | `destinations` | `overlap` |
| At most 12 origin and destination pairs | `destinations` | `too_many` |
| The last return day after the first departure day | `latestReturn` | `return_before_departure` |
| A window of at most 186 days | `latestReturn` | `window_too_long` |
| Stays of 1 to 30 days | `minStayDays`, `maxStayDays` | `out_of_range` |
| The longest stay not shorter than the shortest | `maxStayDays` | `shorter_than_min` |
| The shortest stay fits the window | `minStayDays` | `stay_longer_than_window` |
| One of the server's check intervals | `checkIntervalMinutes` | `not_a_choice` |
| Names of at most 100 characters (trimmed) | `name` | `too_long` |
| No control characters in names | `name` | `control_characters` |
| A new search still has a trip that leaves today or later | `latestReturn` | `in_the_past` |
| A new search starts within 365 days | `earliestDeparture` | `too_far_ahead` |

A trip is `over` once no stay of the shortest length can still leave. It is
not checked any more, keeps its price history, and cannot be resumed or
checked; it can still be renamed, deleted, or given a new search.
