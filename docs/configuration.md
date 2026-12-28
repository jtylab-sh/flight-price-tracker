# Configuration

The server reads its settings from environment variables, once, at startup.
With Docker Compose, put them in `.env` next to `compose.yaml` (see
`.env.example`). Each one can also be passed as a command line flag of the
same name, for example `--log-level debug`.

| Variable | Default | What it does |
|---|---|---|
| `PORT` | `8080` | Port the HTTP server listens on. A server whose port is taken stops at start, before it checks anything. |
| `DATABASE_URL` | `sqlite:///data/fpt.db` | SQLite database: `sqlite://` and the path of its file. The file is created if missing (`new database` in the log, with its path: look there when your trips seem gone), its folder is not. One server at a time: a second one on the same database would search and send every alert twice, so it stops at start ([the lock file](#the-lock-file)). In a container, mount the folder of the file, not only the file. Before 1.0 a database from a version with another schema is not upgraded: the server stops at start, naming the file; delete it and set the app up again. |
| `WEB_DIST` | `/app/web` | Folder of the built web app. Without an `index.html` there, only the API is served and a warning is logged. |
| `LOG_LEVEL` | `info` | Log filter: `error`, `warn`, `info`, `debug`, `trace` or `off`, optionally per module, for example `info,tower_http=debug` to log every request. The name of a module alone (`info,tower_http`) means everything it logs. A value the server does not understand never stops it: it runs with `info` and the log says `LOG_LEVEL not understood`, with the value and the ones it takes. Four things show at every level, `off` too: that line, the setup code of a server without accounts (nobody could create the first account without it), the warning that the database [could not be locked](#the-lock-file), and why a server stopped or could not start. The passkey library's own logs stay off at every level, since they would show challenges and credentials, and so do the MCP library's, since a client could fill the log with them. |
| `LOG_FORMAT` | `pretty` (`json` in the image) | `pretty` for people, `json` for log collectors. |
| `PUBLIC_URL` | none | The address people open, for example `https://flights.example.com`. Needed when a reverse proxy rewrites the `Host` header: requests from this origin then still pass the cross-origin check. It starts with `http://` or `https://`; [what else it can hold](#public_url). Empty is the same as not set. Alerts end with a link to the trip page when it is set (it has the Book button), else with the booking link. Passkeys need it to be `https` with a host name (`http://localhost` too, for development): its host is the passkeys' relying party, so they work only at that host, and a new host name stops the passkeys made for the old one. Without it, or over plain HTTP elsewhere, passkeys are off and passwords still work. The address agents connect to (`mcpUrl` in `GET /api/server`) is made from it; [MCP](api.md#mcp) works without it too. |
| `APPRISE_URL` | none (`http://apprise:8000` in `compose.yaml`) | Where the [Apprise API](https://github.com/caronc/apprise-api) is, the service that sends alerts. Unset or empty: no alerts are sent, a warning is logged and Settings says so. Same URL rules as `TRAVELPAYOUTS_BASE_URL`. |
| `DIGEST_WEEKDAY` | `monday` | The day the [weekly summary](#weekly-summary) goes out, `monday` to `sunday`, in the server's time zone. |
| `DIGEST_HOUR` | `8` | The hour it goes out, 0 to 23 (on the hour), in the server's time zone. |
| `TZ` | none (UTC) | The server's time zone, for the weekly summary's day and hour: a zone name such as `Europe/Rome`, a POSIX TZ string such as `CET-1CEST,M3.5.0,M10.5.0/3`, or the path of a zone file such as `/etc/localtime` (a path under a `zoneinfo` folder is read as the zone name after it). A leading `:` is ignored. Unset or empty: UTC. One the server cannot read (a typo such as `Europe/Roma`) stops the server at start, naming the value; the other commands (`healthcheck`, `openapi`, `reset-password`) still run. |
| `TRAVELPAYOUTS_TOKEN` | none | API token of [Travelpayouts](https://www.travelpayouts.com/), a price source (free; in your account under Profile, API token). Never logged. Without any price source the server runs and trips can be added, but no prices are checked and a warning is logged. |
| `TRAVELPAYOUTS_BASE_URL` | `https://api.travelpayouts.com` | Where the Travelpayouts API is. Meant for tests (a fake price source) and proxies; a path is kept, so `https://proxy.example/tp` works. The token is sent to this host, so point it only at a host you trust. Must be an `http` or `https` URL without a query or credentials (`user:password@` is refused). Redirects are not followed. |
| `SERPAPI_KEY` | none | API key of [SerpApi](https://serpapi.com/), for Google Flights prices (in your account under Api Key; see [not confirmed yet](#serpapi-not-confirmed-yet)). Never logged and never part of a cache key; it is sent to `SERPAPI_BASE_URL` only. |
| `SERPAPI_BASE_URL` | `https://serpapi.com` | Where SerpApi is. Meant for tests (a fake price source) and proxies; a path is kept. The key is sent to this host, so point it only at a host you trust. Same URL rules as `TRAVELPAYOUTS_BASE_URL`. Redirects are not followed. |
| `SERPAPI_MONTHLY_SEARCHES` | `250` | SerpApi searches the server may spend in a calendar month (UTC), 1 to 1000000. Set it to your plan's searches or fewer: the free plan has 250. |
| `SERPAPI_TRIP_INTERVAL_HOURS` | `24` | Hours before SerpApi checks the same trip again, 1 to 720, whatever the trip's interval. The other sources follow the trip's interval. |
| `RYANAIR_ENABLED` | `false` | `true` asks [Ryanair](https://www.ryanair.com/)'s public fare finder too. Its terms allow personal, non-commercial use only, so it is off unless you turn it on. No key. |
| `RYANAIR_BASE_URL` | `https://services-api.ryanair.com` | Where Ryanair's fare finder is. Meant for tests (a fake price source) and proxies; a path is kept. Same URL rules as `TRAVELPAYOUTS_BASE_URL`. Redirects are not followed. |
| `DESCRIBE_API_KEY` | none | API key of [Anthropic](https://platform.claude.com/), for [Describe your trip](#describe-your-trip): a model reads what a person types about a trip. Every text read is billed to it. Unset or empty: off. Never logged; it is sent to `DESCRIBE_BASE_URL` only. |
| `DESCRIBE_MODEL` | `claude-haiku-5-5` | The model that reads the texts, by its ID. It decides [the cost](#describe-your-trip). Empty is the same as not set. |
| `DESCRIBE_BASE_URL` | `https://api.anthropic.com` | Where the Anthropic API is. Meant for tests (a fake model) and proxies; a path is kept. The key and the texts are sent to this host, so point it only at a host you trust. Same URL rules as `TRAVELPAYOUTS_BASE_URL`. Redirects are not followed. |
| `DESCRIBE_PER_PERSON` | `20` | Texts read for one person in 24 hours at most, 1 to 1000. |
| `DESCRIBE_PER_MONTH` | `300` | Texts read for everybody together in a calendar month (UTC) at most, 1 to 1000000. |
| `CHECK_INTERVAL_MINUTES` | `360` | Minutes between price checks of a trip that does not choose its own interval, 60 to 10080. A trip can choose 1, 3, 6, 12 or 24 hours. |
| `CHEAPEST_OPTIONS` | `3` | How many of the cheapest options each trip keeps and shows, 1 to 20. |
| `SAFETY_LIST_REFRESH_DAYS` | `7` | Days between two reads of the official [safety lists](#safety-lists), 0 to 365. `0` turns the refresh off: the lists stay as bundled with the release. |
| `DEFAULT_CURRENCY` | `EUR` | Currency of new trips that do not choose one. One of AUD, BRL, CAD, CHF, CNY, CZK, DKK, EUR, GBP, HKD, HUF, ILS, INR, JPY, KRW, MXN, NOK, NZD, PLN, RON, SEK, SGD, THB, TRY, USD, ZAR. |

The defaults of `DATABASE_URL` and `WEB_DIST` match the container image, so
Compose users normally set none of these. If you change `PORT`, change the
port mapping in `compose.yaml` too.

Logs go to stderr.

### When the server does not start

A setting that cannot work stops the server at start, before it checks a
price or sends a message, instead of running with something quietly off. The
log says why, whatever `LOG_LEVEL` is.
With Compose the container then keeps restarting: `docker compose logs app`
shows the line, and `docker compose up -d` starts it again once `.env` is
right.

| The log says | What to do |
|---|---|
| `error: PUBLIC_URL: "nas.local:8080" is not a whole web address: write http://nas.local:8080 or https://nas.local:8080, as the browser shows it, or remove PUBLIC_URL` | Do that ([examples](#public_url)). A name and password in the value show as `...`. |
| `error: APPRISE_URL: expected an address that starts with http:// or https://, without a query or credentials`, or the same with a `..._BASE_URL` | Correct the setting it names, for example `http://apprise:8000`. |
| `error: invalid value 'Haiku 5.5' for '--describe-model <DESCRIBE_MODEL>': expected a model ID, such as claude-haiku-5-5` | Write the model's ID as Anthropic lists it, or remove the setting. |
| `DESCRIBE_API_KEY has characters no key has: copy the key again, or remove DESCRIBE_API_KEY` | Do that. A key that Anthropic refuses does not stop the server: the start makes no call. |
| `another server is running on the database /data/fpt.db: stop it first, or give this one a DATABASE_URL of its own` | Two servers use the same database, for example one started by hand beside the container. Stop one of them. |
| `cannot listen on port 8080` | Another program, or another copy of the server, has the port. Stop it or change `PORT`. |
| `DATABASE_URL must name a SQLite file, such as sqlite:///data/fpt.db`, or `cannot open the database` with the file's name | Correct `DATABASE_URL`, or remove it in the container; the file's folder must exist and be writable. |

#### PUBLIC_URL

| Value | What happens |
|---|---|
| `https://flights.example.com`, also with a port, a path or a `/` at its end | Used as it is. |
| `https://flights.example.com/?a=1`, `https://flights.example.com?` | Works; the query is left out. |
| `https://ada@flights.example.com`, also with a password | Works; the name and the password are left out, so no message shows them. When a proxy asks for them, the browser asks you after you open a link. |
| Empty | The same as not set. |
| `flights.example.com` | The server stops. Write `https://flights.example.com`. |
| `nas.local:8080`, `flights.example.com:443` | The server stops. Write `http://nas.local:8080`, `https://flights.example.com`. |
| `ftp://flights.example.com` | The server stops. Write `https://` or `http://`, as the browser shows it. |

#### The lock file

The running server holds a lock on an empty file next to the database,
`fpt.db.lock`. The file can stay there: the system lets go of the lock when
the server ends, also when it is killed, so an old file never blocks the next
start. Never delete it while the server runs: a second server could then
start on the same database.

A file that another user made, such as a run as `root`, works too when the
server can read it. When it cannot, or the file system has no locks, the
server starts and the log says `cannot lock the database, run only one server
on it`, whatever `LOG_LEVEL` is. If another user made the file, stop every server, delete it and start
again.

In a container, mount the folder that holds the database, as `compose.yaml`
does with `/data`, never only the database file. With only the file mounted,
each container has a lock file of its own: two servers then run on the same
database, **without a warning**. SQLite needs the folder too, for the files it
keeps next to the database.

## Price checks

With a price source set, the server checks each trip every
`CHECK_INTERVAL_MINUTES` (or the trip's own interval), one trip at a time,
plus up to 5% so trips added together spread out. A trip whose window has
passed (no stay of the shortest length can still leave; for a one-way, its
last day to leave) is over: it is not checked any more and keeps its price
history.

A new trip, or a trip whose airports, dates, stay, currency or filters
change, is checked right away, and so is a trip checked on request ("Check now", once an
hour has passed since its last check). Each account has 10 of these
immediate checks an hour; beyond them a new or changed trip waits for its
normal schedule. An account has at most 50 trips, and a new search must start
within 365 days. `GET /api/server` gives these limits to the web app.

A check fails only when no source answered and one of them failed; it then
keeps the known prices and is retried after 15 minutes, then 30, 60 and so
on, never later than the trip's interval; "Check now" waits for that retry.
A rate-limited or failing call to a source is retried twice within the check
first, unless the source has not answered since another request failed. A
SerpApi search is never retried: it may have been billed. When the source
asks to wait (`Retry-After`), no trip calls it before then. A request the
source refuses or answers in a way the server cannot read (one route or
month) gives no prices and the rest of the check goes on. Answers are reused
for an hour (a week for a Ryanair route without fares, a day for an empty
month of a route with fares), so trips that ask the same thing share one
call. An empty answer fails that call only.

## Price sources

| Source | Setting | Prices | Kept for | Limits |
|---|---|---|---|---|
| SerpApi (Google Flights) | `SERPAPI_KEY` | Google Flights at the time of the search | the trip interval of SerpApi plus 12 hours (36 by default), longer when the interval stretches | `SERPAPI_MONTHLY_SEARCHES` a month, one check per trip every `SERPAPI_TRIP_INTERVAL_HOURS` or more |
| Ryanair | `RYANAIR_ENABLED` | a few hours old, Ryanair flights only | 24 hours | none |
| Travelpayouts | `TRAVELPAYOUTS_TOKEN` | found by Aviasales users in the last 48 hours | 48 hours | none |

A trip chooses which sources it asks (in the API, `sources`); by default
every configured source. The sources without a quota (Ryanair,
Travelpayouts) are asked first and SerpApi last, so its searches go to the
dates the others found cheapest. A chosen source the server does not have is
passed over; when the server has none of the trip's sources, the trip asks
the server's sources without a quota, never SerpApi. Each source keeps its
own prices, and the trip shows the cheapest per route and day; at the same
price, the one seen last. A price missing from a source's answer is kept for
that source's time above after it was last seen. The trip page tells which
sources answered, which were skipped or held and why. Changing the sources
is not a new search: prices, history and alerts stay. `GET /api/server`
reports each source: configured or not, its caps, whether it is held and
why, and when the month resets; the calls this month and today, and the
daily share (with the cap and the date it tells the month's calls), only to
the admin.

A trip's filters (most stops, longest travel time, weekdays) and the
account's blocked airlines leave prices out before they are saved; the trip
page says how many each source left out. A price a source does not describe
well enough is left out while the filter is set. Ryanair's travel time is an
estimate from its local times, with an hour of margin, so a fare close to
the limit may be left out. SerpApi is told the filters and trusted for what
its answer leaves out (the way back); with a longest travel time, its price
calendar only chooses the dates its flight searches then price. When no
dates in the window fit the trip's days and stay, no source is asked.
Details: [architecture](architecture.md#filters-and-passengers).

A source that asks to wait longer than a minute (`Retry-After`) is held for
every trip until then, a day at most. A redirect, or a page in place of
data, holds a source for an hour: it blocks this server or moved. SerpApi is
held for a day when it fails twice in a row and the second answer cannot be
read, since it may bill each one; this is logged as an error. A source that
is only down is not held: every trip still asks it.

A source whose format changed gives no prices. For Travelpayouts and
Ryanair the log then has a `price requests without a usable answer` line for
check after check; one now and then is only an odd route.

Explore asks only Travelpayouts, at most 144 times an hour for each account
(a year of months from 12 airports). Beyond that a search answered in the
last hour still opens, and a new one waits.

**Travelpayouts** prices are a guide, not a quote: days nobody searched have
no price, and the fare may have changed when you book.

**Ryanair** answers one route, one way, a month at a time, with the cheapest
fare per day. Round trips are our combination of two one-way fares (the
cheapest return within the stay range), not a fare Ryanair sells as one, and
the booking link opens Ryanair's search for those dates. A route Ryanair does
not fly gives no prices, and is not asked again for a week when no month
asked had fares; an empty month of a route with fares (not on sale yet, or
sold out) is asked again after a day. A trip in a currency Ryanair does not quote (it answers USD, for
example, in euros) gets no Ryanair prices: the trip page says so, and
Ryanair is not asked for that trip again until its search changes. A 401 or
403 also holds Ryanair for an hour: it needs no key, so a refusal means it
blocks this server. Its terms allow personal, non-commercial use only, which
is why it is off until you turn it on.

**SerpApi** searches cost money, so the server spends them deliberately:

- Every search the server sends is counted, in the database, per UTC day,
  also one that fails or never reaches SerpApi. SerpApi's documentation says
  failed searches are not billed, but this is not confirmed (see below). So a
  wrong key, or an outage at SerpApi, also uses up searches of the month.
- The month never goes over `SERPAPI_MONTHLY_SEARCHES`, and a day never over
  its share: what the days before left of the month, divided by the days
  left, rounded up (250 a month is 9 on 1 January). A quiet day leaves more
  for the days after it, and the budget lasts until the month ends. Checks,
  "Check now", new and changed trips spend from the same count.
- SerpApi checks a trip at most once every `SERPAPI_TRIP_INTERVAL_HOURS`
  (24 by default), counted from when it was last asked for the trip,
  answered or not. This holds for "Check now" and after an edit too: a trip
  whose search changes gets SerpApi prices when its interval allows; the
  other sources answer meanwhile.
- When the daily share cannot give every trip that uses SerpApi its turn,
  the interval stretches until it can: trips times 3 searches, divided by
  the daily share, in days. Its prices are kept as much longer, so they do
  not vanish between turns. `GET /api/server` shows the interval in use.
  The trips counted are those of every account, so one account with many
  trips makes every trip wait longer for SerpApi. Accounts beyond the admin
  arrive in a later version; a share per account is planned with them.
- A check spends at most 3 searches. The first check of a trip, with no
  prices known yet, reads Google's price calendar (one search covers 60
  departure days, for the first origin and destination and the middle stay
  length). Later checks search the 3 most promising date pairs the other
  sources and earlier checks found, each covering every origin and
  destination of the trip at once.
- A check never sends the same search twice, however it failed. A failed
  search ends SerpApi's part of that check, unless SerpApi refused that one
  search only: the check's other searches are then still sent. A 429 holds
  SerpApi for a day: it answers that when the plan's searches are used up,
  and also over its hourly limit, so a 429 of the hourly kind also waits a
  day.
- A capped source is skipped, and the trip's other sources answer.

Example, Milan (MXP, LIN, BGY) to Madeira (FNC), 1 January to 28 March,
5 to 7 days: the first check spends 2 searches (the calendar from MXP, for
1 January to 1 March and 2 to 22 March), every later check 3, once a day,
so about 93 searches a month for this trip. With the free plan's 250, two
such trips fit. Three need 9 searches a day while the share is 8 on most
days, so each trip's SerpApi interval stretches to about 27 hours; with six
trips, to about 54. Every trip still gets its turn, and the searches last
the month.

When every source of a trip is capped or skipped, the check succeeds without
new prices and the known prices stay.

### SerpApi: not confirmed yet

The SerpApi source is written from SerpApi's public documentation for the
Google Flights and Google Flights Calendar engines, and its tests use
answers built from that documentation. It has not been run against the real
service. Not confirmed yet:

- whether the price of a round trip search's first answer covers the whole
  round trip, without the follow-up request with `departure_token`;
- what `total_duration` measures (read as the outbound travel time);
- whether `departure_id` and `arrival_id` take several airports separated by
  commas;
- what the calendar search answers for days without flights, and how many
  days one search covers;
- whether searches without results, and searches that fail, are billed;
- what an invalid key and a used up quota answer;
- which country Google prices for: no `gl` is sent, so it may price as for a
  customer in the United States;
- whether a round trip with several departure airports can come back to a
  different airport than it left from.
- whether `stops`, `max_duration` and `exclude_airlines` hold for the way
  back too, and whether the calendar engine applies `stops` and
  `exclude_airlines` to the days it prices: the way back and calendar days
  are taken as passing the trip's filters on SerpApi's word;
- whether a flight search's price for several `adults` is the total for
  all of them (it is divided by their number, rounded up);
- whether the calendar engine takes `adults` at all: it is not sent, and
  its price is taken for one adult;
- whether `max_duration` counts the layovers (taken as the whole travel
  time each way, first departure to last arrival).
- what a one-way search (`type=2`, flights and calendar) answers: taken as
  the same shape as a round trip's, its price the one-way fare.

## Describe your trip

With `DESCRIBE_API_KEY` set, Add trip has a box above its form: a person
describes a trip in their own words, presses "Fill in the form", and the form
starts again with what was read (airports, dates, stay, filters) for them to
check and save. The box says that the text and today's date go to Anthropic.
Nothing is sent before the button is pressed. Without the key the box is not
there and nothing is sent.

One text is one call to Anthropic. It is given up after 20 seconds and never
repeated. What is sent, and what not:
[Security](../SECURITY.md#describe-your-trip).

**What it costs.** A text takes about 2,000 tokens in and 700 out, and at
worst about 4,000 of each. At Anthropic's
[prices](https://platform.claude.com/docs/en/about-claude/pricing) of
December 2026, estimated and not measured:

| `DESCRIBE_MODEL` | One text, about | 300 texts, about | 300 texts, at worst about |
|---|---|---|---|
| `claude-haiku-5-5` | $0.0006 | $0.17 | $0.72 |
| `claude-sonnet-5-6` | $0.011 | $3.30 | $14 |
| `claude-opus-5-6` | $0.022 | $6.60 | $29 |

Another model works when it takes structured outputs and an effort level, as
all current ones do.

**What bounds it.** `DESCRIBE_PER_PERSON` counts from a person's first text,
in memory, so a restart starts it over. `DESCRIBE_PER_MONTH` is counted in the
database. Both count a text before it is sent and never give it back, since
one that failed may have been billed. The log has a line for each, with the
tokens and the month's count. You can also set a limit in dollars in
Anthropic's console.

When a text could not be read, the person is only told that; the log says why:

| The log says (`trip text not read`) | What it means |
|---|---|
| `the provider answered 401 ...: check DESCRIBE_API_KEY` (or 403) | Anthropic refuses the key. |
| `the provider answered 404 ...: check DESCRIBE_MODEL` | There is no such model, or the key may not use it. |
| `the provider answered` 400 or 402 | No credit left, a limit you set in the console, a model without an effort level, or a key scoped to the whole organization: the server names no workspace, so create the key for one workspace. |
| `the provider answered` 429, 500 or 529, `did not answer in time`, `cannot be reached` | An outage or too many calls: it passes. |
| `the model stopped before the end of its answer`, `the answer is not in the form asked for` | The model's answer to this one text was not usable. |

## Alerts

Each account sets its own notification URLs in Settings, one or more
[Apprise URLs](https://github.com/caronc/apprise/wiki#notification-services)
such as `ntfy://ntfy.sh/my-topic`, `mailto://...` or `tgram://...`. An
alert goes out when a check finds a price lower than any price the trip has
seen before; the first price a trip finds sends "tracking started" once. A
price equal to or higher than the lowest sends nothing. Changing a trip's
airports, dates, stay, currency or filters starts it over, so its next price
is a first price again. Changing the blocked airlines starts every trip of
the account that is not over again: the unpaused ones are checked as soon
as the checker gets to them, without using the account's immediate checks,
and quietly: a trip that already had a price sends no "tracking started",
only the lows after it.

Prices are per person. For a trip of several passengers the alert adds the
total ("€120 per person, about €360 for 3 passengers"). It is an estimate
for Travelpayouts, Ryanair and SerpApi's price calendar, which price one
adult; SerpApi's flight searches are asked for the whole party, and the
price per person is rounded up, so the total is never understated.

The alert is saved together with the check's prices, then sent through
Apprise, to each URL on its own and to all of them at once, so a slow mail
server holds up neither the other URLs nor the price checks. A URL that
fails (the service refuses it, or Apprise gets no answer from it within 30
seconds) is tried again after 1 minute, then 2, 4 and so on up to once an
hour; the URLs that already have the alert are not sent it again. An alert
a day old is out of date, so it is given up, also when the server was off
meanwhile. A URL Apprise cannot use ends the alert at once. A given up alert shows
in Settings ("the last alert or summary could not be delivered") and in the log, until
the URLs are saved again or a test message reaches all of them. Each URL
gets each alert at least once: when an answer from Apprise is lost (a
restart, a timeout) that one message can arrive twice. A newer low replaces
an alert not yet delivered, and a changed search deletes it. Delivered and
given up alerts are deleted after 30 days. An account without notification
URLs records no alerts, so setting URLs later does not send old ones.

Settings can send a test message, at most once every 30 seconds per account.
It goes to each URL on its own and reports the last that failed. Saving the
same URL twice keeps it once. (Apprise skips an invalid or denied URL
without a word when the same call has a valid one; sending one URL per call
is what makes such a URL fail visibly.) The URLs often hold a token, so the
server never logs them and never sends them back: Settings shows each as its
scheme and a short fingerprint of its hash. The generic webhook schemes
(`json`, `xml`, `form`, `apprise` and their `s` forms) are refused, because
they post to any address; see `SECURITY.md`.

The Apprise container in `compose.yaml` uses about 150 MB of memory. It
runs read-only as uid 1000, keeps nothing, publishes no port and logs no
targets (see `SECURITY.md`). It answers `200` when the service took the
message, `424` when it failed (after about 4 seconds for a host that cannot
be reached) and `400` for a URL it cannot use or denies.

## Weekly summary

Once a week, at `DIGEST_WEEKDAY` and `DIGEST_HOUR` in the server's time
zone (`TZ`), every account with notification URLs gets one message through
them, in its language: "Your trips this week", then a block per active
trip (not paused, not over) with its best price now and its dates, how that
compares with a week ago (lower or higher by how much, the same, or new
this week when the trip had no price then), its lowest price so far and,
with `PUBLIC_URL`, a link to the trip. A trip without a price says so. An
account gets nothing when none of its active trips has the weekly summary on.

What a trip sends is its own choice: two switches on the trip, "New lowest
price" (the alert, and the first price found) and "Weekly summary". Settings
holds the account's defaults for new trips, both on at first; changing them
changes no existing trip. Trips added before these switches existed have
both on.

"A week ago" is the best price of the last check at least seven days
before, from the price history the trip page charts. The summary only reads
what the checks stored: it never checks a price and never spends a SerpApi
search.

An account gets at most one summary a week, across restarts: the server
records each one before sending it, and does not record another for the
account within six days. A server that was down at the hour sends it when
it is back, if that is within a day of the hour; later, it waits for the
next week. A summary is delivered like an alert (each URL on its own, retried
for a day) and a given up one shows in Settings in the same place. Settings
also has "Send it now", which sends the account's summary at once without
counting as the week's; it shares the test message's limit of one every 30
seconds.

The time zone's rules come from the IANA time zone database built into the
server (the `jiff-tzdb` crate), not from the system's zone files (only a
`TZ` that is a path outside a `zoneinfo` folder reads one), so the
image and a bare install keep the same hour, summer time included. A change
of a country's rules reaches the server with an update of that crate. An
hour that summer time skips comes at the end of the gap; an hour that
happens twice is sent at the first. Settings shows the time of the next
summary in the reader's own time zone.

## Safety lists

Settings can leave out every airline on an official safety list (today the
EU Air Safety List, Annex A). The server keeps each list in its database,
starting from the copy bundled with the release, and refreshes it every
`SAFETY_LIST_REFRESH_DAYS` days (at start too, when the last refresh
started longer ago than that, whether it was used or not). A refresh is two requests to the European
Commission's site: the
[official page](https://transport.ec.europa.eu/transport-themes/eu-air-safety-list_en)
and the Excel file it links (about 160 KB together). They carry the
server's user agent, `flight-price-tracker/<version>`, and nothing about
your instance or its accounts. `SAFETY_LIST_REFRESH_DAYS=0` turns them off;
the bundled copy then stays until the next release brings a newer one.

The official file is someone else's and will change shape one day, so a
refresh is used only when every check passes:

- Download: answer 200, at most 4 MB each, the usual timeouts, no redirects,
  and the file opens as an Excel workbook of at most 100 parts, none
  unpacking past 2 MB and all together past 8 MB (counted as they unpack,
  before anything is read). The sheet is read cell by cell; a cell with
  text outside columns A to D or rows 1 to 2000, or with more than 2000
  bytes of text, rejects the file. The file is read off the server's main
  tasks, and a crash while reading it is a rejection.
- Shape: the sheet `Annex A` exists; its header row names the airline, the
  certificate, the ICAO designator and the state, in that order; every row
  under it has a name and a state; a designator is three capital letters,
  `Unknown` or empty.
- Content: the number of rows and of airlines the server can map stays
  between 70% and 150% of the stored list, the share of rows with a
  designator moves by 20 points at most, a few airlines on the list for
  years (Aeroflot, Iraqi Airways, Nepal Airlines) are still there.
- Date: the date the page gives beside the linked file reads as a date, is
  not in the future and is not older than the stored list's.

Otherwise the stored list stays exactly as it was, the server logs one
warning naming the check that failed (`safety list refresh not used, the
stored list stays`, with `reason`), and Settings says since when the
official list could not be read. A refreshed list applies from each trip's
next check. When it adds airlines, the trips of accounts with the list on
whose stored prices one of them set drop those airlines' options and take
as lowest price the lowest one they did not set (with none left, the next
price sets it again without an alert), so later alerts are not measured
against a fare nobody can take. Price history is never deleted. An airline
that leaves the list changes nothing.

## First run and sign-in

A fresh install has no account. Until the first one exists, the server logs a
one-time setup code at every start:

```sh
docker compose logs app | grep setup_code
```

The web app asks for it, together with the username and password of the
admin account. The code proves that whoever creates the admin can read the
server's log, so nobody who merely reaches a new install first can take it
over. It stops working once the admin exists.

Sign-in sets a session cookie. Its kind follows the page that signed in (the
browser's `Origin` header, or `Sec-Fetch-Site` when a proxy strips it): over
HTTPS (behind a reverse proxy) it is `__Host-fpt_session`, marked `Secure`;
over plain HTTP (a LAN address) it is `fpt_session`, because a browser would
drop a `Secure` cookie there. Both ways can be used side by side with no
setting. Cookies ignore ports, so on a LAN address the cookie is also sent to
other apps on the same address, and they could overwrite it; use a hostname
of its own or HTTPS when that matters.

A session ends after 30 days without use, and 90 days after sign-in at the
latest. Five wrong passwords for a username start a wait of 30 seconds that
doubles up to 15 minutes. Someone who keeps guessing can delay the owner's
sign-in that way for as long as they keep at it (and at most 15 minutes
after); browsers that are already signed in keep working. Wrong setup codes
are throttled the same way, and so are failed passkey signatures, per
account and apart from the password. Invites are not: a token cannot be
guessed, and a wrong one never holds back a right one. Wrong API keys are
throttled together, which holds back no key that works
([api.md](api.md#api-keys)).

A username has 1 to 64 characters, each an ASCII letter, digit, dot,
underscore or hyphen, starts and ends with a letter or digit, and is unique
without regard to case: no two usernames can look alike.

## Commands

The binary is `fpt`. Without a command it starts the server.

| Command | What it does |
|---|---|
| `fpt healthcheck` | Exits 0 if the server on `PORT` answers on `/api/health`. The image uses it as its Docker healthcheck. |
| `fpt openapi` | Prints the OpenAPI description to stdout. |
| `fpt safety-list-seed eu` | Reads the official safety list, checks it as a refresh does and prints it as the bundled copy, `data/safety-lists/eu.tsv`. For development. |
| `fpt reset-password <username>` | Sets a new password, ends all of that account's sessions and removes its passkeys and API keys (someone who took the account over may have added one). Reads the password from stdin; run from a terminal, it makes a random one and prints it. It works next to the running server, and the new password signs in at once, also when wrong attempts had made the account wait. It never makes a database: when `DATABASE_URL` names none, it says so. |
| `fpt --help` | Lists the options. |

In the container the binary is `/app/fpt`. To reset a lost password:

```sh
docker compose exec app /app/fpt reset-password <username>
```

`compose.yaml` runs the app read-only, with only `/data` and `/tmp`
writable; the command writes only to the database in `/data`, so it works
there as is.
