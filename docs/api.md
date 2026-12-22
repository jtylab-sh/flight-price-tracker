# API

The HTTP API lives under `/api`. Its description is generated from the server
code (utoipa) and committed as [`openapi.json`](openapi.json) (OpenAPI 3.1).
CI fails when the committed file differs from what the server generates. A
running server also serves it at `/api/openapi.json`.

To read it, open `docs/openapi.json` in any OpenAPI viewer or editor.

## Conventions

- Errors are `application/problem+json` (RFC 9457) with `title`, `status` and
  `detail` (English, a fallback for people). The trips and notifications APIs add stable codes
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
  are polled (`GET /api/trips`, `GET /api/trips/{id}`, `GET /api/server`,
  `GET /api/explore`)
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
| `POST /api/trips` | Adds a trip (origins, destinations, window, stay range, optional name, currency, interval, sources, filters, passengers and what it sends, see below). It is checked right away while the account has immediate checks left this hour. `409 too_many_trips` at 50 trips. |
| `GET /api/trips/{id}` | One trip with its cheapest options that have not left yet (one per route and departure day, each with its `source`), its price history, and `sources`: what each source did in the last check, in the order asked. |
| `PATCH /api/trips/{id}` | Changes a trip, pauses or resumes it. A new search (airports, dates, stay, currency or filters) drops its prices and is checked like a new trip; the order of the airports and weekdays does not count. Changing `sources`, `passengers`, `newLowAlerts` or `weeklyDigest` is not a new search. `409 trip_over` when resuming a trip that is over. |
| `DELETE /api/trips/{id}` | Deletes a trip and its prices. |
| `POST /api/trips/{id}/check` | Checks a trip as soon as the checker is free. `409` with `no_price_source`, `trip_over` or `trip_paused`; `429` with `checked_recently` (within an hour of the last check), `retry_scheduled` (failing, a retry is planned) or `hourly_checks_used`. |
| `GET /api/me/notifications` | Whether the server sends alerts (`alertsAvailable`, false without `APPRISE_URL`), whether the account has notification URLs, what a new trip starts with (`newLowAlerts`, `weeklyDigest`, both on at first), each URL masked as its scheme and a hash fingerprint (`ntfy://… #3f9a1c`), and `lastFailure` (`{at, error}`) when the latest finished alert or weekly summary could not be delivered. URLs are never answered in full. |
| `PUT /api/me/notifications` | Changes the notification settings and answers like the `GET`; a field left out stays as it is. `urls` replaces the account's notification URLs (a URL given twice kept once; an empty list removes them) and clears `lastFailure`; `newLowAlerts` and `weeklyDigest` set what a new trip starts with, and change no existing trip. |
| `POST /api/me/notifications/test` | Sends a test message to each of the account's URLs on its own: `200 {"delivered": true, "error": null}`, or `delivered: false` with the last `error`: `unreachable` (no connection to Apprise), `refused` (Apprise cannot use a URL) or `failed` (a service did not take it or did not answer within 30 s). Delivered to every URL, it clears `lastFailure`, as saving the URLs does. `409` with `alerts_off` or `no_notification_urls`; `429 test_sent_recently` within 30 seconds of the last test or summary sent now. |
| `POST /api/me/notifications/digest` | Sends the account's weekly summary now, as it would be at this moment; it does not count as the week's. Answers like the test, with the same limit (one test or summary every 30 seconds, `429 test_sent_recently`); `409` with `alerts_off`, `no_notification_urls` or `no_active_trips` (no trip that is active, not paused or over, has the weekly summary on, or there is no trip). |
| `GET /api/explore` | Where to go cheaply: the cheapest round trip to each destination airport from `origins` (IATA codes joined by commas, at most 12), leaving in `month` (`YYYY-MM`), with a stay of `minStayDays` to `maxStayDays`, optionally at most `maxPrice` (minor units) and `direct=true`. Cheapest first, one option per destination, in the trip options' shape (`origin`, `destination`, dates, `price`, `airline`, `airlineName`, stops, travel times, `source`, `bookingUrl`, `observedAt`), in the server's currency. The account's blocked airlines and safety lists apply. Prices are Travelpayouts' cached fares (found by Aviasales users over the last days, not a live search), reused for an hour. `503` without a `code` when the server has no Travelpayouts (see `sources` in `GET /api/server`), when it is held (it asked to wait or refused us; Explore holds it too, for checks as well) or when it did not answer (or not within 20 seconds), `detail` saying which, with `Retry-After` when known; the source returns 1000 fares per airport at most, the dearest cut beyond; `400` for a missing or malformed parameter; `422` for broken rules (see below). |
| `GET /api/airlines` | Every airline in service as `{code, name}`, sorted by code, for choosing blocked ones. Sent with an ETag and cached a day: it changes only with a new server version. |
| `GET /api/me/blocked-airlines` | The account's blocked airlines and the official safety lists, `{"airlines": [{"code": "FR", "name": "Ryanair"}], "safetyLists": [{"id": "eu", "date": "2026-12-11", "airlines": 53, "link": "https://...", "checkedAt": "2026-12-22T09:00:00Z", "failingSince": null, "on": true}]}`, with an ETag. `name` is null for an airline no longer in `GET /api/airlines`. Each list the server keeps a copy of: the date of the official file it was made from, how many of its airlines have an IATA code (the ones left out), the official page, the last read of the official file that was used (null before the first or with the refresh off), since when reads could not be used (null when the last one was; the stored copy still applies), and whether the account leaves its airlines out (on for an account made since the lists came, off for older ones). |
| `PUT /api/me/blocked-airlines` | Changes them and answers like the `GET`; a field left out stays as it is. `airlines` replaces the block list (codes in any case, each kept once, an empty list for none); `safetyLists` the lists turned on (`["eu"]`, an empty list for none). What the account leaves out is the block list plus every airline on the lists turned on. When that changes, every trip of the account that is not over starts again, like a new search: the unpaused ones are due at once, without using the account's immediate checks, and a trip that had a price sends no "tracking started" alert. `422` with `field` `airlines` and `unknown_airline` for a code neither in `GET /api/airlines` nor already blocked; an unknown list is refused like any malformed body. |
| `GET /api/server` | The default and allowed check intervals, the default and allowed currencies, how many cheapest options trips keep, whether a price source is configured, every limit the trip form needs, `defaultSources` (the order a trip without its own uses), `sources`, one entry per source (see below), when the weekly summary goes out next (`nextDigestAt`, an instant in UTC; then every week at the same local hour) and the server's time zone (`timeZone`). |

### Sources

A trip's `sources` is a list of `serpapi`, `ryanair` and `travelpayouts`,
each kept once; missing, `null` or empty means the server's default, every
configured source (`defaultSources`). Sources without a quota are asked
first and SerpApi last; the order of the list decides among each. A source
that is not configured is accepted and passed over; when none of the trip's
sources is configured, the trip asks the configured sources without a
quota, never SerpApi. The web app should offer only the sources
`GET /api/server` reports as `configured`.

Each entry of `sources` in `GET /api/server` has `source`, `configured`,
`off` (why not: `no_key`, or `not_enabled` for Ryanair, whose terms allow
personal, non-commercial use only, else `null`), `setting` (the variable
that turns it on), `staleAfterHours` (how long its prices are kept),
`monthlyCap`, `dailyShare` (what is left of the month over the days left)
and `tripIntervalHours` (the interval in use, stretched when the daily share
cannot give every trip its turn; all three `null` without caps),
`callsThisMonth` and `callsToday` (`null` unless you are the admin), `hold`
(`{until, reason}` while the source is held for the whole server, else
`null`; `reason` is `rate_limited` or `bad_answer`) and
`resetsAt` (when the month's count starts over, the first of next month at
00:00 UTC).

Each entry of a trip's `sources` (`GET /api/trips/{id}`) has `source`,
`outcome` (`answered`, `skipped` or `failed`), `skipped` (`monthly_cap`,
`daily_share`, `trip_interval`, `currency` when the source does not quote
the trip's currency, or `no_dates` when no dates in the window fit the
trip's stay and weekdays; else `null`), `failure` (the failure kind, as
in the trip's `lastError`, else `null`), `hold` (as above, when the source
was held), `prices` (how many prices it gave) and `leftOut` (how many route
and departure days had prices, none of which passed the trip's filters or
blocked airlines). The field is missing until the trip's first check, and
after a new search.

### Filters and passengers

All optional, so a client that sends none gets a trip without limits for one
passenger. `maxStops` (0, 1 or 2) and `maxTravelMinutes` (first departure to
last arrival, stopovers included) hold for each way; `null` for any.
`departureWeekdays` and `returnWeekdays` list the days (`monday` to
`sunday`) the trip may leave and come back on, by the local departure date;
empty, or all seven, for any. A price a source does not describe well enough to tell is
left out while the filter is set (see
[architecture](architecture.md#filters-and-passengers)). `passengers` (1 to
9, default 1) does not change the search: every price stays per person, and
the client multiplies it for a total, an estimate for sources that price one
adult. `newLowAlerts` (an alert for a new lowest price, and for the first
price) and `weeklyDigest` (a place in the weekly summary) are the trip's own;
left out of a new trip, they are the account's defaults from
`GET /api/me/notifications`, and left out of a change, they stay.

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
| At most 2 stops | `maxStops` | `not_a_choice` |
| A longest travel time of 60 to 2880 minutes | `maxTravelMinutes` | `out_of_range` |
| 1 to 9 passengers | `passengers` | `out_of_range` |
| Names of at most 100 characters (trimmed) | `name` | `too_long` |
| No control characters in names | `name` | `control_characters` |
| A new search still has a trip that leaves today or later | `latestReturn` | `in_the_past` |
| A new search starts within 365 days | `earliestDeparture` | `too_far_ahead` |

### Explore rules

| Rule | `field` | `code` |
|---|---|---|
| At least one origin | `origins` | `required` |
| Known airports (IATA codes, any case) | `origins` | `unknown_airport` |
| At most 12 origins | `origins` | `too_many` |
| Stays of 1 to 30 days | `minStayDays`, `maxStayDays` | `out_of_range` |
| The longest stay not shorter than the shortest | `maxStayDays` | `shorter_than_min` |
| A month that is not over | `month` | `in_the_past` |
| A month that starts within 365 days | `month` | `too_far_ahead` |
| A highest price above 0 | `maxPrice` | `out_of_range` |

### Notification URL rules

A `422` on `PUT /api/me/notifications` names each broken rule with `field`
`urls`:

| Rule | `code` |
|---|---|
| At most 10 URLs | `too_many_urls` |
| Each of the form `scheme://...`, at most 2048 characters, no spaces or control characters | `not_an_apprise_url` |
| No generic webhooks (`json`, `xml`, `form`, `apprise` and their `s` forms) | `scheme_not_allowed` |

A trip is `over` once no stay of the shortest length can still leave. It is
not checked any more, keeps its price history, and cannot be resumed or
checked; it can still be renamed, deleted, or given a new search.
