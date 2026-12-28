# API

The HTTP API lives under `/api`. Its description is generated from the server
code (utoipa) and committed as [`openapi.json`](openapi.json) (OpenAPI 3.1).
CI fails when the committed file differs from what the server generates. A
running server also serves it at `/api/openapi.json`.

To read it, open `docs/openapi.json` in any OpenAPI viewer or editor.

## Conventions

- Errors are `application/problem+json` (RFC 9457) with `title`, `status` and
  `detail` (English, a fallback for people). Refusals add stable codes for
  the web app to word in every language: a `422` for broken rules lists every
  one in `errors`, each `{ "field": "latestReturn", "code": "in_the_past" }`;
  a `409` or `429` has a `code`, such as `trip_over` or `checked_recently`.
  The `429` after wrong passwords, codes, passkeys or API keys has none, nor
  the `409` of a setup already done. A `429` says in `Retry-After` how many
  seconds to wait.
- A request body that has not arrived whole after 30 seconds is answered
  `408`.
- Request bodies refuse unknown fields (`422`), so a misspelt field is never
  a change that silently does nothing; `null` is refused on fields that
  cannot be empty.
- A change says only what changes: a field left out stays as it is. The
  lists that several devices, scripts and agents may be changing at once (a
  trip's `origins`, `destinations`, `returnOrigins` and
  `returnDestinations`, the account's `airlines` and `safetyLists`) also
  take only the items to add and to remove, `{"add": ["BGY"], "remove":
  ["LIN"]}`, either one alone too: what was added or removed elsewhere
  meanwhile stays. Adding what is there, or removing what is not (a wrong
  code too), changes nothing and is no error. A plain list replaces the
  whole list. Weekdays and `sources` are always whole lists: the last
  change replaces one made elsewhere meanwhile.
- A method an address does not take answers `405` with the methods it takes
  in `Allow`.
- Every response carries an `x-request-id` header. The same id is on the
  server's log lines for that request.
- Answers to reads are `Cache-Control: private`. All others are `no-store`:
  some carry a secret that is shown once, as a new API key or an invite's
  token. Reads that can be large or are polled (`GET /api/trips`,
  `GET /api/trips/{id}`, `GET /api/server`, `GET /api/explore`,
  `GET /api/airlines`, `GET /api/me/blocked-airlines`) send a weak `ETag`
  and answer `304 Not Modified` to a matching `If-None-Match`.
- JSON fields are camelCase. Dates are `YYYY-MM-DD` calendar dates; times are
  RFC 3339 in UTC. Prices are `{ "amount": 14200, "currency": "EUR" }`, the
  amount in minor units (cents).
- Sign-in sets a session cookie (`__Host-fpt_session` over HTTPS,
  `fpt_session` over plain HTTP; see [configuration.md](configuration.md)).
  Endpoints that need it say so with the `session` security scheme and answer
  `401` without a valid session, as they do once the account is removed.
- The web app sends the id of the account it shows as `x-account-id`. When
  another account is signed in by then (the browser's tabs share the cookie),
  the answer is `401`. Other clients can leave the header out.
- Requests that change something (`POST`, `PATCH`, `PUT`, `DELETE`) are
  refused with `403` when a browser sends them from another site's page
  (`Sec-Fetch-Site`, or `Origin` against `Host` and `PUBLIC_URL`).

## Endpoints today

"Signed in" endpoints work on the account's own things only: another
account's trip or passkey answers `404`, as if it did not exist (see
[Accounts](#accounts)). "Admin" endpoints answer `403` to other accounts.
"Key" is what an [API key](#api-keys) needs to be to call it: `read` (any
key), `change`, or `no`, never.

| Method and path | Who | Key | What it does |
|---|---|---|---|
| `GET /api/health` | anyone | read | `200 {"status":"ok"}` when the server is up and the database answers. |
| `GET /api/openapi.json` | anyone | read | The OpenAPI description. |
| `GET /api/auth/status` | anyone | no | Whether the first account still has to be created, who is signed in, and whether passkey sign-in works here (`passkeys`, see [Accounts](#accounts)). |
| `POST /api/auth/setup` | anyone, with the setup code | no | Creates the admin account with the setup code from the log, and signs it in. |
| `POST /api/auth/login` | anyone | no | Signs in with username and password. |
| `POST /api/auth/accept-invite` | anyone, with an invite | no | Creates an account with an invite (`token`, `username`, `password`, `locale`, the same rules as setup) and signs it in, `201`. The invite is used up. `401` without a code for any invite that does not work (unknown, used, revoked or expired: the answer does not say which); `409 username_taken`. |
| `POST /api/auth/passkey/challenge` | anyone | no | Starts a passkey sign-in: `ceremonyId` and `options` (WebAuthn request options as JSON, with no `allowCredentials`: the browser offers any passkey it has for this server). `409 passkeys_off`. |
| `POST /api/auth/passkey` | anyone | no | Finishes it with `ceremonyId` and `credential` (what `navigator.credentials.get()` gave, as its `toJSON()`) and signs the passkey's owner in, answering like login. `401` without a code whatever failed. |
| `POST /api/auth/logout` | signed in | no | Ends this browser's session. |
| `PATCH /api/me` | signed in | no | Changes the signed-in account's language. |
| `GET /api/me/passkeys` | signed in | no | The account's passkeys: `id`, `name`, `createdAt` and `lastUsedAt` (null until it signs someone in). Works with passkeys off. |
| `POST /api/me/passkeys/challenge` | signed in | no | Starts adding a passkey: `ceremonyId` and `options` (WebAuthn creation options as JSON: a discoverable credential, user verification required, the account's passkeys excluded). `409 passkeys_off`. |
| `POST /api/me/passkeys` | signed in | no | Finishes it with `ceremonyId`, `name` (1 to 64 characters, trimmed, no control characters) and `credential` (what `navigator.credentials.create()` gave, as its `toJSON()`): `201` with the passkey. `422` when the ceremony expired, was used or is another account's, when the passkey cannot be verified, or when it was added already. |
| `PATCH /api/me/passkeys/{id}` | signed in | no | Renames one of the account's passkeys (`name`). `404` for any other. |
| `DELETE /api/me/passkeys/{id}` | signed in | no | Removes one of the account's passkeys; it signs nobody in any more, and every other session of the account ends. `404` for any other. |
| `GET /api/me/api-keys` | signed in | no | The account's API keys: `id`, `name`, `kind` (`read` or `change`), `createdAt` and `lastUsedAt` (to the hour, null until it is used). |
| `POST /api/me/api-keys` | signed in | no | Makes one from a `name` (1 to 64 characters, trimmed, no control characters) and a `kind`: `201`, as in the list, plus the `key`, answered only this once. `409 too_many_api_keys` at 20 keys. |
| `DELETE /api/me/api-keys/{id}` | signed in | no | Revokes one of the account's API keys: it stops working at once. `404` for any other. |
| `GET /api/trips` | signed in | read | The signed-in user's trips, each with its status, last and next check and best price. |
| `POST /api/trips` | signed in | change | Adds a trip (type, origins, destinations, an open jaw's way back, window, stay range, optional name, currency, interval, sources, filters, passengers and what it sends, see below). It is checked right away while the account has immediate checks left this hour. `409 too_many_trips` at 50 trips. With an `Idempotency-Key` header (any text of up to 64 characters) the same request can be sent again after a lost answer: within an hour, and until the server restarts, it gets the trip the first one made. The server remembers the last 100 keys of each account. |
| `POST /api/describe-trip` | signed in | no | Reads what a person typed about a trip (`{"text": "..."}`, trimmed, 1 to 500 characters) and answers a draft of it, to check and save with `POST /api/trips`. The draft has the names of a new trip: `tripType`, `earliestDeparture`, `latestReturn`, `minStayDays`, `maxStayDays`, `maxStops`, `maxTravelMinutes` and `passengers`, null when the text does not say, and the lists `origins`, `destinations`, `returnOrigins`, `returnDestinations` (IATA codes), `departureWeekdays` and `returnWeekdays`, empty then. `notFound` names the places whose airports are not clear: none has that name, or several countries have it. All null and empty when the text has no trip in it. The draft may break the [trip rules](#trip-rules) (dates in the past, too many airports): saving it checks them. Nothing is saved here. One call to a model each time ([what is sent](../SECURITY.md#describe-your-trip)). `422` with `field` `text` and `required` or `too_long`; `429 readings_used`, with `Retry-After`, when the account's texts of 24 hours or everybody's of the month are used up; `503` without a `code` when the server has no key for it (`maxDescriptionLength` in `GET /api/server` is null) or the text could not be read, which [counts as one](configuration.md#describe-your-trip). |
| `GET /api/trips/{id}` | signed in | read | One trip with its cheapest options that have not left yet (one per route and departure day, each with its `source`), its price history, and `sources`: what each source did in the last check, in the order asked. |
| `PATCH /api/trips/{id}` | signed in | change | Changes a trip, pauses or resumes it; the result must meet the rules of its type, so a round trip becomes a one-way with `minStayDays`, `maxStayDays` and `returnWeekdays` cleared (`null`, `null`, `[]`), and any type other than an open jaw with `returnOrigins` and `returnDestinations` cleared (`[]`). A new search (type, airports, dates, stay, currency or filters) drops its prices and is checked like a new trip; the order of the airports and weekdays does not count. Changing `sources`, `passengers`, `newLowAlerts` or `weeklyDigest` is not a new search. Airports can be [added and removed](#conventions) one by one; the rules hold for the list that makes, so removing the last one is refused. `409 trip_over` when resuming a trip that is over. |
| `DELETE /api/trips/{id}` | signed in | no | Deletes a trip and its prices. |
| `POST /api/trips/{id}/check` | signed in | change | Checks a trip as soon as the checker is free. Takes one of the account's immediate checks of this hour, or none when the trip is due already or being checked. `409` with `no_price_source` (no source on this server prices the trip's type), `trip_over` or `trip_paused`; `429` with `checked_recently` (within an hour of the last check), `retry_scheduled` (failing, a retry is planned) or `hourly_checks_used`. |
| `GET /api/me/notifications` | signed in | no | Whether the server sends alerts (`alertsAvailable`, false without `APPRISE_URL`), whether the account has notification URLs, what a new trip starts with (`newLowAlerts`, `weeklyDigest`, both on at first), each URL masked as its scheme and a hash fingerprint (`ntfy://… #3f9a1c`), and `lastFailure` (`{at, error}`) when the latest finished alert or weekly summary could not be delivered. URLs are never answered in full. |
| `PUT /api/me/notifications` | signed in | no | Changes the notification settings and answers like the `GET`; a field left out stays as it is. `urls` replaces the account's notification URLs (a URL given twice kept once; an empty list removes them) and clears `lastFailure`; `newLowAlerts` and `weeklyDigest` set what a new trip starts with, and change no existing trip. |
| `POST /api/me/notifications/test` | signed in | no | Sends a test message to each of the account's URLs on its own: `200 {"delivered": true, "error": null}`, or `delivered: false` with the last `error`: `unreachable` (no connection to Apprise), `refused` (Apprise cannot use a URL) or `failed` (a service did not take it or did not answer within 30 s). Delivered to every URL, it clears `lastFailure`, as saving the URLs does. `409` with `alerts_off` or `no_notification_urls`; `429 test_sent_recently` within 30 seconds of the last test or summary sent now. |
| `POST /api/me/notifications/digest` | signed in | no | Sends the account's weekly summary now, as it would be at this moment; it does not count as the week's. Answers like the test, with the same limit (one test or summary every 30 seconds, `429 test_sent_recently`); `409` with `alerts_off`, `no_notification_urls` or `no_active_trips` (no trip that is active, not paused or over, has the weekly summary on, or there is no trip). |
| `GET /api/explore` | signed in | no | Where to go cheaply: the cheapest round trip to each destination airport from `origins` (IATA codes joined by commas, at most 12), leaving in `month` (`YYYY-MM`), with a stay of `minStayDays` to `maxStayDays`, optionally at most `maxPrice` (minor units) and `direct=true`. Cheapest first, one option per destination, in the trip options' shape (`origin`, `destination`, dates, `price`, `airline`, `airlineName`, stops, travel times, `source`, `bookingUrl`, `observedAt`), in the server's currency. The account's blocked airlines and safety lists apply. Prices are Travelpayouts' cached fares (found by Aviasales users over the last days, not a live search), reused for an hour. `429 explore_calls_used` when the account's searches made the server ask Travelpayouts 144 times this hour (searches answered in the last hour still work). `503` without a `code` when the server has no Travelpayouts (see `sources` in `GET /api/server`), when it is held (it asked to wait or refused us; Explore holds it too, for checks as well) or when it did not answer (or not within 20 seconds), `detail` saying which, with `Retry-After` when known; the source returns 1000 fares per airport at most, the dearest cut beyond; `400` for a missing or malformed parameter; `422` for broken rules (see below). |
| `GET /api/airlines` | signed in | read | Every airline in service as `{code, name}`, sorted by code, for choosing blocked ones. Sent with an ETag and cached a day: it changes only with a new server version. |
| `GET /api/me/blocked-airlines` | signed in | read | The account's blocked airlines and the official safety lists, `{"airlines": [{"code": "FR", "name": "Ryanair"}], "safetyLists": [{"id": "eu", "date": "2026-12-11", "airlines": 53, "link": "https://...", "checkedAt": "2026-12-22T09:00:00Z", "failingSince": null, "on": true}]}`, with an ETag. `name` is null for an airline no longer in `GET /api/airlines`. Each list the server keeps a copy of: the date of the official file it was made from, how many of its airlines have an IATA code (the ones left out), the official page, the last read of the official file that was used (null before the first or with the refresh off), since when reads could not be used (null when the last one was; the stored copy still applies), and whether the account leaves its airlines out (on for a new account). |
| `PUT /api/me/blocked-airlines` | signed in | no | Changes them and answers like the `GET`; a field left out stays as it is. `airlines` replaces the block list (codes in any case, each kept once, an empty list for none) and `safetyLists` the lists turned on (`["eu"]`, an empty list for none); either can also [add and remove](#conventions) only some. What the account leaves out is the block list plus every airline on the lists turned on. When that changes, every trip of the account that is not over starts again, like a new search: the unpaused ones are due at once, without using the account's immediate checks, and a trip that had a price sends no "tracking started" alert. `422` with `field` `airlines` and `unknown_airline` for a code neither in `GET /api/airlines` nor already blocked; an unknown list is refused like any malformed body. |
| `GET /api/server` | signed in | read | The default and allowed check intervals, the default and allowed currencies, how many cheapest options trips keep, whether a price source is configured, every limit the trip form needs, `defaultSources` (the order a trip without its own uses), `sources`, one entry per source (see below), when the weekly summary goes out next (`nextDigestAt`, an instant in UTC; then every week at the same local hour) and the server's time zone (`timeZone`), whether passkeys work here (`passkeys`), how long a text for `POST /api/describe-trip` may be (`maxDescriptionLength`; `null` when this server reads none), and where agents connect (`mcpUrl`, from `PUBLIC_URL`; `null` without it, then it is `/api/mcp` at the address the app is open at). |
| `POST /api/mcp` | anyone, with an API key | read | The [MCP server](#mcp) for AI agents. It takes a key only, no session: `401` without one that works. |
| `GET /api/users` | admin | no | Every account: `id`, `username`, `isAdmin`, `createdAt`. |
| `DELETE /api/users/{id}` | admin | no | Removes an account with everything of it: trips, prices, history, alerts, weekly summaries, settings, sessions, passkeys and API keys. Its sessions and keys end at once. `409 last_admin` for the only admin; `404` for no such account. |
| `GET /api/invites` | admin | no | The invites that can still be used: `id`, `createdAt`, `expiresAt`. Expired ones are deleted here. |
| `POST /api/invites` | admin | no | A new invite, `201`: as in the list, plus its `token`, answered only this once. It works once, for 7 days. |
| `DELETE /api/invites/{id}` | admin | no | Revokes an invite that can still be used. `404` for any other. |

### Accounts

The first account, made at setup, is the admin. Nobody can sign up: every
other account comes from an invite the admin makes, and is a plain user.
There are no other roles. Everyone signs in with a username and password,
and with passkeys once they add one. A username has 1 to 64 characters,
each an ASCII letter, digit, dot, underscore or hyphen, starts and ends
with a letter or digit, and is unique without regard to case, so no two
usernames look alike (no Cyrillic `а` for a Latin `a`, no invisible
characters, no `ada.` next to `ada`). Setup, invites and sign-in answer
`422` for one that breaks the rule, with `field` `username` and `code`
`required`, `too_long`, `not_allowed_characters` or `punctuation_at_ends`.

**What is whose.** Each account has its own trips (with their options,
price history and sources), alerts and weekly summaries, notification URLs
and defaults, blocked airlines and safety list choices, language, sessions,
passkeys and API keys. Every query is scoped to the signed-in account, so another
account's thing answers `404`. These are the server's, the same for
everyone: the source configuration and holds, the safety lists' copies and
their refresh (both set by the environment), the price cache and Explore
cache (a price one account's check fetched can answer another's same
search), and the sources' budgets: the monthly caps and daily shares are
the server's and every account's trips spend them together. Only the admin
sees the call counts (`callsThisMonth`, `callsToday`) and the daily share
(`dailyShare`, which with the cap and the date tells the month's calls),
and manages accounts and invites.

**Invites.** `POST /api/invites` answers a `token` (64 hex characters, 32
random bytes) once; the server keeps only its SHA-256, with when it was made
and when it expires (7 days later). The web app puts the token in the
link's fragment (after `#`), which browsers do not send to servers, so it
stays out of logs. Accepting deletes the invite in the same transaction
that creates the account, so it works once; revoking deletes it too. An
invite that does not work always answers the same `401`, and the username
is checked only after the invite, so neither answer tells anything about
accounts. A taken username leaves the invite usable.

**Passkeys.** They need `PUBLIC_URL` set to the server's `https` address
with a host name (or `http://localhost` for development); without it,
`passkeys` is false in `GET /api/auth/status` and `GET /api/server`, and
the two challenge endpoints answer `409 passkeys_off`. The host is the
passkey's relying party: a passkey works only there, so a new host name in
`PUBLIC_URL` stops the old passkeys (they stay listed, to remove). Sign-in
needs no username: the passkey is discoverable and carries the account's
random handle (not its id or username). Each ceremony (a challenge and its
answer) is kept in the server's memory for 5 minutes and answers once,
even when the answer fails; a restart ends the ones in progress. Per
passkey the server keeps its credential id, its name, the verified
credential (public key, signature counter and flags, as JSON), when it was
added and when it last signed someone in. A signature counter that goes
backwards is refused. Every failed passkey sign-in answers the same `401`.
Removing a passkey ends every other session of the account, since one may
have been opened with it; `fpt reset-password` ends them all and removes
the account's passkeys and API keys.

**Throttling.** Failed passkey signatures are slowed like wrong
passwords: 5 free failures, then a wait of 30 seconds that doubles per
failure up to 15 minutes, answered `429` with `Retry-After`, forgotten
after an hour without one, in memory. Passwords count per username
(a password set with `fpt reset-password` starts a new count, so it works at
once; a sign-in answered `503`, the server being busy, does not count),
passkeys per account, apart from its password. Only a signature checked
against one of the account's passkeys counts: an answer to a ceremony the
server no longer has (unknown, expired, or pushed out by a flood of
others) or naming a passkey it does not have is refused without counting
against anyone. Wrong API keys share one count, which never holds back a
key that works (see [API keys](#api-keys)). Invites are not throttled: a token cannot be guessed, and
a count shared by everyone would let anyone hold back a real invitee, so a
valid invite always goes through.

| Refusal | `code` |
|---|---|
| Accepting an invite with a username another account has (`409`) | `username_taken` |
| Removing the only admin (`409`) | `last_admin` |
| A passkey challenge without an `https` `PUBLIC_URL` (`409`) | `passkeys_off` |
| An API key more than the account may have (`409`) | `too_many_api_keys` |

### API keys

A key lets a script or an agent use the API as the person who made it,
without their password: `Authorization: Bearer fpt_...`. It is `fpt_` and 64
hex characters (32 random bytes). The server shows it once and keeps only
its SHA-256, with its name, its kind, when it was made and when it was last
used (written at most once an hour).

- A **read** key reads trips, prices and what a trip form needs, blocked
  airlines included. A **change** key also adds, changes, pauses, resumes
  and checks trips, within the limits of a signed-in person: it can use up
  the server's paid searches ([Security](../SECURITY.md#api-keys)). The
  "Key" column above is the whole list, and the OpenAPI description names
  the kind on each operation (the `apiKey` scheme).
- Everything else needs a sign-in, and answers any key `403`: signing in
  and out, passkeys, the keys themselves, people and invites, the account's
  settings, where its alerts go, deleting a trip, Explore, since a script
  could use up its person's searches of the hour, and describing a trip,
  which costs the server money and which an agent can do itself. An endpoint added
  later is closed to keys until somebody opens it (`auth/api_keys/access.rs`).
- A key is never an admin, whoever made it: `GET /api/server` answers it
  without the call counts.
- With a key the request's cookies do not count, and no cookie is set. The
  cross-origin check stays: a request that carries another site's `Origin`
  is refused. Answers have the same `Cache-Control` as for a session. A
  bearer token that does not start with `fpt_` is not a key and is ignored,
  so a proxy that adds its own does not sign anybody out.
- A wrong key and a revoked one get the same `401` on every endpoint, with
  `WWW-Authenticate: Bearer`. After 5 of them the server answers `429` with
  `Retry-After`, waiting as it does for passwords. All wrong keys share that
  count and keys that work are not held back by it: a key cannot be
  guessed, so the wait only slows a flood.

### MCP

`POST /api/mcp` is a [Model Context Protocol](https://modelcontextprotocol.io)
server over Streamable HTTP: an agent such as Claude connects to it with an
[API key](#api-keys) in the `Authorization` header and gets tools for the
key's person. It is not in `openapi.json`, since MCP describes itself.
How to connect: [README](../README.md#connect-an-agent).

| Tool | Key | Arguments | What it does |
|---|---|---|---|
| `find_airports` | read | `query` | Airports by city, name or IATA code, at most 12, best match first. A `query` has at most 100 characters. Two searches run at once on the server; one that waits 5 seconds for its turn is refused as busy. |
| `list_trips` | read | none | The person's trips, as `GET /api/trips`. |
| `get_trip` | read | `tripId` | One trip, as `GET /api/trips/{id}` without the price history. |
| `create_trip` | change | as `POST /api/trips` | Adds a trip. |
| `change_trip` | change | `tripId`, `changes` (as `PATCH /api/trips/{id}`) | Changes, pauses or resumes a trip. Airports are best [added and removed](#conventions) one by one: the person may have changed the list meanwhile. |
| `check_trip` | change | `tripId` | Queues a check of a trip, as `POST /api/trips/{id}/check`. |

- A tool runs the same code as the endpoint next to it, with the same
  limits. No tool deletes anything. A read key is not offered the change
  tools, and is refused when it calls one.
- Every answer is the data in the shapes of this API, as
  `structuredContent` and as JSON text. A refusal is a tool result with
  `isError` and a sentence that says what to fix, for example `origins:
  unknown airport code (find_airports has the codes)`.
- It speaks the protocol of 2026-07-28 and the earlier ones that start with
  `initialize`, without sessions: a restart interrupts nobody, `GET` and
  `DELETE` answer `405`.
- There is no OAuth before 1.0: a client that can only sign in with OAuth
  cannot connect.
- Another site's page cannot use it: a request with a foreign `Origin` gets
  `403`, and a page that reaches the server under another name (DNS
  rebinding) has no key.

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
`monthlyCap` and `tripIntervalHours` (the interval in use, stretched when
the daily share cannot give every trip its turn; both `null` without caps),
`dailyShare` (what is left of the month over the days left; `null` without
caps), `callsThisMonth` and `callsToday` (all three `null` unless you are
the admin), `hold`
(`{until, reason}` while the source is held for the whole server, else
`null`; `reason` is `rate_limited`, `source_error` or `bad_answer`) and
`resetsAt` (when the month's count starts over, the first of next month at
00:00 UTC).

Each entry of a trip's `sources` (`GET /api/trips/{id}`) has `source`,
`outcome` (`answered`, `skipped` or `failed`), `skipped` (`monthly_cap`,
`daily_share`, `trip_interval`, `currency` when the source does not quote
the trip's currency, or `no_dates` when no dates in the window fit the
trip's stay and weekdays; else `null`), `failure` (the failure kind, as
in the trip's `lastError`, else `null`), `hold` (as above, when the source
was held), `prices` (how many prices it gave), `leftOut` (how many route
and departure days had prices, none of which passed the trip's filters or
blocked airlines), and `faresOut` and `faresBack`: for a trip the source
makes of one-way fares (Ryanair, and Travelpayouts for one-ways and open
jaws), how many route and days had a fare that passed the trip's filters
on its own, out and back, within the window (out early enough for the
shortest stay, back after it). With `prices` 0 they say which half was
found: `faresOut` without `faresBack` is "found the way out, nothing back
yet", the reverse "found the way back, nothing out", both "fares both
ways, but none that fit the stay together". Both are 0 when the source
prices the whole trip as one fare, and `faresBack` is always 0 for a
one-way. The field is missing until the trip's first check, and after a
new search.

### Trip types

`tripType` is `round_trip` (missing means this), `one_way` or `open_jaw`;
everything else (sources, filters, cheapest options, history, alerts, the
weekly summary, blocked airlines, pause and check now) works the same for
the three.

- A **round trip** goes from an origin to a destination and back between
  the same two airports, leaving on or after `earliestDeparture` and back by
  `latestReturn`, after a stay of `minStayDays` to `maxStayDays` (days from
  the departure to the return's departure).
- A **one-way** has no way back: it leaves between `earliestDeparture` and
  `latestReturn` (the same day for a single day), and has no stay range
  (`null` in a trip; refused in a request) and no `returnWeekdays`.
- An **open jaw** goes out from an origin to a destination and comes back
  from one of `returnOrigins` to one of `returnDestinations`, for example
  out from Milan (MXP, BGY, LIN) to Lisbon (LIS) and back from Porto (OPO).
  `returnDestinations` missing or empty, also once a change removes the
  last one, means the trip's origins (and follows them when they change).
  The way back cannot leave from an origin or land at a destination, and its
  two lists cannot share an airport. The stay counts like a round trip's.
  Other types have both lists empty, and refuse them.

Each option has `returnDate`, `returnOrigin` and `returnDestination` (the way
back; `null` for a one-way) and `returnTicket`. `returnTicket` is `null` when
one ticket covers the trip. An open jaw made of two one-way fares (from
Travelpayouts or Ryanair) is **two separate tickets**: `price` is both
together, `bookingUrl` books the way out, and `returnTicket` is the way
back's own `{price, bookingUrl}`. `airline` and `flightNumber` are the way
out's; `returnAirline`, `returnAirlineName` and `returnFlightNumber` are
the way back's whenever the source names its own flight back (any trip
made of one-way fares: a Ryanair round trip has `"FR"` there too), and
`null` when the source prices the whole trip as one fare. Both tickets always come
from the same source: a fare out from one source and back from another are
not combined. Two separate tickets are not one booking: a missed
connection on one does not protect the other.

Open jaws work best on short routes with low-cost airlines, where one-way
fares cost about half a return (out from Milan to Lisbon and back from
Porto in March 2027: about 32 EUR out and 20 EUR back, Travelpayouts,
checked in December 2026). On long-haul routes two one-way fares often
cost far more than one open-jaw ticket from a full-service airline, which
no source here prices. And Travelpayouts is a cache of what others
searched: it may never have one of the legs (in December 2026 it had no
fare from Osaka to Milan in February, April or May 2027, so out to Tokyo
and back from Osaka found nothing), and the trip then shows no price, its
`faresOut` counting the days it found the way out for.

SerpApi never prices an open jaw: Google Flights has multi-city searches,
but what the price of the first answer covers is not documented (each
later leg takes another paid search), its calendar has none, and no one
could try it without a key. Open jaws do not count towards its daily share
(see [architecture](architecture.md#trip-types)).

### Filters and passengers

All optional, so a client that sends none gets a trip without limits for one
passenger. `maxStops` (0, 1 or 2) and `maxTravelMinutes` (first departure to
last arrival, stopovers included) hold for each way, and so does the block
list; `null` for any.
`departureWeekdays` and `returnWeekdays` list the days (`monday` to
`sunday`) the trip may leave and come back on, by the local departure date
of each way (an open jaw's way back included); empty, or all seven, for
any. A one-way has only `departureWeekdays`. A price a source does not describe well enough to tell is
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
| Known airports (IATA codes, any case) | `origins`, `destinations`, `returnOrigins`, `returnDestinations` | `unknown_airport` |
| No airport on both sides | `destinations` | `overlap` |
| An open jaw's way back neither leaves from an origin nor lands at a destination or where it leaves | `returnOrigins`, `returnDestinations` | `overlap` |
| A source on this server prices the type (checked when the server has sources, for a new trip or a new type) | `tripType` | `no_price_source` |
| At most 12 origin and destination pairs | `destinations` | `too_many` |
| An open jaw: at most 12 pairs out and back together | `returnOrigins` | `too_many` |
| An open jaw: where its way back leaves from | `returnOrigins` | `required` |
| Return airports only for an open jaw | `returnOrigins`, `returnDestinations` | `not_for_trip_type` |
| The last return day after the first departure day (a one-way: not before it) | `latestReturn` | `return_before_departure` |
| A window of at most 186 days | `latestReturn` | `window_too_long` |
| A stay range for a round trip or an open jaw | `minStayDays`, `maxStayDays` | `required` |
| No stay range or return weekdays for a one-way | `minStayDays`, `maxStayDays`, `returnWeekdays` | `not_for_trip_type` |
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
| A new search has dates, from today on, that fit its weekdays and stay (looked at when it breaks no other rule) | `departureWeekdays` | `no_dates` |

A trip is `no_source` while no price source on this server prices its
type: none is configured, or it is an open jaw and only SerpApi is (a
trip made before the sources changed). It is not checked, its
`nextCheckAt` is `null` and Check now answers `409 no_price_source`, until
a source that prices it is configured; it can still be edited, paused or
deleted.

A trip is `over` once no stay of the shortest length can still leave (a
one-way: once its last day to leave has passed). It is
not checked any more, keeps its price history, and cannot be resumed or
checked; it can still be renamed, deleted, or given a new search.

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
