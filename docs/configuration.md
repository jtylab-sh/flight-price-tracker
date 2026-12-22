# Configuration

The server reads its settings from environment variables, once, at startup.
With Docker Compose, put them in `.env` next to `compose.yaml` (see
`.env.example`). Each one can also be passed as a command line flag of the
same name, for example `--log-level debug`.

| Variable | Default | What it does |
|---|---|---|
| `PORT` | `8080` | Port the HTTP server listens on. |
| `DATABASE_URL` | `sqlite:///data/fpt.db` | SQLite database. The file is created if missing, and migrations run at startup. |
| `WEB_DIST` | `/app/web` | Folder of the built web app. Without an `index.html` there, only the API is served and a warning is logged. |
| `LOG_LEVEL` | `info` | Log filter: `error`, `warn`, `info`, `debug` or `trace`, optionally per module, for example `info,tower_http=debug` to log every request. |
| `LOG_FORMAT` | `pretty` (`json` in the image) | `pretty` for people, `json` for log collectors. |
| `PUBLIC_URL` | none | The address people open, for example `https://flights.example.com`. Only needed when a reverse proxy rewrites the `Host` header: requests from this origin then still pass the cross-origin check. Alerts end with a link to the trip page when it is set (it has the Book button), else with the booking link. |
| `APPRISE_URL` | none (`http://apprise:8000` in `compose.yaml`) | Where the [Apprise API](https://github.com/caronc/apprise-api) is, the service that sends alerts. Unset or empty: no alerts are sent, a warning is logged and Settings says so. Same URL rules as `TRAVELPAYOUTS_BASE_URL`. |
| `TRAVELPAYOUTS_TOKEN` | none | API token of [Travelpayouts](https://www.travelpayouts.com/), the price source (free; in your account under Profile, API token). Without it the server runs and trips can be added, but no prices are checked and a warning is logged. Never logged. |
| `TRAVELPAYOUTS_BASE_URL` | `https://api.travelpayouts.com` | Where the Travelpayouts API is. Meant for tests (a fake price source) and proxies; a path is kept, so `https://proxy.example/tp` works. The token is sent to this host, so point it only at a host you trust. Must be an `http` or `https` URL without a query or credentials (`user:password@` is refused). Redirects are not followed. |
| `CHECK_INTERVAL_MINUTES` | `360` | Minutes between price checks of a trip that does not choose its own interval, 60 to 10080. A trip can choose 1, 3, 6, 12 or 24 hours. |
| `CHEAPEST_OPTIONS` | `3` | How many of the cheapest options each trip keeps and shows, 1 to 20. |
| `DEFAULT_CURRENCY` | `EUR` | Currency of new trips that do not choose one. One of AUD, BRL, CAD, CHF, CNY, CZK, DKK, EUR, GBP, HKD, HUF, ILS, INR, JPY, KRW, MXN, NOK, NZD, PLN, RON, SEK, SGD, THB, TRY, USD, ZAR. |

The defaults of `DATABASE_URL` and `WEB_DIST` match the container image, so
Compose users normally set none of these. If you change `PORT`, change the
port mapping in `compose.yaml` too.

Logs go to stderr.

## Price checks

With `TRAVELPAYOUTS_TOKEN` set, the server checks each trip every
`CHECK_INTERVAL_MINUTES` (or the trip's own interval), one trip at a time,
plus up to 5% so trips added together spread out. A trip whose window has
passed (no stay of the shortest length can still leave) is over: it is not
checked any more and keeps its price history.

A new trip, or a trip whose airports, dates, stay or currency change, is
checked right away, and so is a trip checked on request ("Check now", once an
hour has passed since its last check). Each account has 10 of these
immediate checks an hour; beyond them a new or changed trip waits for its
normal schedule. An account has at most 50 trips, and a new search must start
within 365 days. `GET /api/server` gives these limits to the web app.

A failed check keeps the known prices and is retried after 15 minutes, then
30, 60 and so on, never later than the trip's interval; "Check now" waits for
that retry. A rate-limited or failing call to the source is retried twice
within the check first, and when the source asks to wait (`Retry-After`), no
trip calls it before then. A request the source refuses (one route or month)
gives no prices and the rest of the check goes on. Answers are reused for an
hour, so trips that ask the same thing (same route, month and stay range)
share one call.

Travelpayouts reports prices that Aviasales users found in the last 48 hours,
so they are a guide, not a quote: days nobody searched have no price, and the
fare may have changed when you book. A price missing from one answer is kept
until 48 hours after it was last seen.

## Alerts

Each account sets its own notification URLs in Settings, one or more
[Apprise URLs](https://github.com/caronc/apprise/wiki#notification-services)
such as `ntfy://ntfy.sh/my-topic`, `mailto://...` or `tgram://...`. An
alert goes out when a check finds a price lower than any price the trip has
seen before; the first price a trip finds sends "tracking started" once. A
price equal to or higher than the lowest sends nothing. Changing a trip's
airports, dates, stay or currency starts it over, so its next price is a
first price again.

The alert is saved together with the check's prices, then the checker sends
it through Apprise, to each URL on its own. A URL that fails (the service
refuses it, or Apprise gets no answer from it within 30 seconds) is tried
again after 1 minute, then 2, 4 and so on up to once an hour, for a day; the
URLs that already have the alert are not sent it again, and the ones that
failed are tried after the others, so a slow mail server does not hold them
up. A URL Apprise cannot use ends the alert at once. A given up alert shows
in Settings ("the last alert could not be delivered") and in the log, until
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
are throttled the same way.

## Commands

The binary is `fpt`. Without a command it starts the server.

| Command | What it does |
|---|---|
| `fpt healthcheck` | Exits 0 if the server on `PORT` answers on `/api/health`. The image uses it as its Docker healthcheck. |
| `fpt openapi` | Prints the OpenAPI description to stdout. |
| `fpt reset-password <username>` | Sets a new password and ends all of that account's sessions. Reads the password from stdin; run from a terminal, it makes a random one and prints it. |
| `fpt --help` | Lists the options. |

In the container the binary is `/app/fpt`. To reset a lost password:

```sh
docker compose exec app /app/fpt reset-password <username>
```

`compose.yaml` runs the app read-only, with only `/data` and `/tmp`
writable; the command writes only to the database in `/data`, so it works
there as is.
