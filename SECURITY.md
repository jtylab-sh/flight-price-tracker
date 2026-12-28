# Security

Please report vulnerabilities privately through GitHub: on the repository's
**Security** tab, choose **Report a vulnerability**. Do not open a public
issue.

## Accounts

- The first account is the admin, made with a one-time code from the
  server's log. Nobody can sign up: every other account comes from an invite
  the admin makes, and is a plain user.
- An invite link works once, within 7 days, for **whoever makes an account
  with it first**: send it privately, and revoke one that went astray.
- Each account sees only its own trips, alerts, notification URLs, passkeys
  and API keys, and the app does not show them to the admin either. Whoever
  runs the server can still read all of it in the database file.
- The price sources' budgets are shared: every account's trips spend the same
  monthly searches.
- Passwords are stored as Argon2id hashes; session tokens, invite tokens and
  API keys as SHA-256; of a passkey, only the public part. The database file
  alone signs nobody in, but it holds the trips and the notification URLs.
- Removing an account deletes everything that is its own and signs it out
  everywhere. `fpt reset-password` signs an account out everywhere and
  removes its passkeys and API keys.

## What leaves the server

As installed, the server contacts one outside host by itself. The others are
contacted only once a setting turns them on. Every request carries the app's
name and version. These are the default hosts: `APPRISE_URL` and the settings
that end in `_BASE_URL` send the same things, tokens and keys included, to
another one ([configuration](docs/configuration.md)).

| Host | When | What it gets |
|---|---|---|
| `transport.ec.europa.eu` | Every `SAFETY_LIST_REFRESH_DAYS` days, 7 by default; `0` turns it off | Two downloads ([Safety lists](docs/configuration.md#safety-lists)) |
| `api.travelpayouts.com` | `TRAVELPAYOUTS_TOKEN` is set | Airports, months, length of stay, currency and whether only direct flights are wanted, with the token. The other filters and the blocked airlines stay on the server |
| `serpapi.com` | `SERPAPI_KEY` is set | Airports, dates, currency, passengers, the most stops, the longest travel time and the airlines the account leaves out (its own list and the safety lists), with the key |
| `services-api.ryanair.com` | `RYANAIR_ENABLED=true` | Airports, months and currency |
| `api.anthropic.com` | `DESCRIBE_API_KEY` is set | [The text a person typed](#describe-your-trip) |

Alerts go to the Apprise API next to the app (`APPRISE_URL=`, empty, turns
them off), which contacts the services in people's
[notification URLs](#notification-urls).

The map comes from OpenFreeMap (`tiles.openfreemap.org`), loaded by the
browser and not by the server: its style, tiles and fonts. So OpenFreeMap
sees each browser's IP address, which part of the world the globe shows and
the address the app is open at, which browsers send along (the `Origin`
header, without the page: the server tells browsers to send no referrer).
It gets no trips, no account and no key.

## Price source keys

`TRAVELPAYOUTS_TOKEN` travels in a request header and `SERPAPI_KEY` as a
query parameter, as SerpApi requires. The server adds the key only to the
request it sends: it is not part of the stored request, the cache key or
any log line, and errors are logged without the request URL. Redirects are
never followed, so a key cannot be carried to another host. Tests check that
the key is not in the error of a failed connection, a refused key or a
redirect whose address carries it.

## Describe your trip

With `DESCRIBE_API_KEY` set, what a person types about a trip goes to
Anthropic, whose model reads it.

- **Sent**: our fixed instructions, today's date and the text, with the app's
  name and version in a header. Nothing about the person: no name, account,
  language, address, or other trip. Nothing is sent without the key, and
  nothing before the person asks for it.
- **Kept**: nothing. Neither the text nor what was read is stored or logged,
  at any level. What Anthropic keeps is up to its terms and your account
  there.
- **The key** travels in a request header to `DESCRIBE_BASE_URL` only.
  Redirects are not followed, and no answer or log line has it.
- **The text is data, not orders.** It may be pasted from an email and try to
  tell the model what to do. The model has no tools, sees no secret and
  nobody else's data, and its answer can only be the values of a trip: it is
  read into strict types, airports come from the server's own table, and
  nothing is saved until the person saves it, under the rules of any trip.
  The worst a text can do is propose a wrong trip to the person who sent it.
  Names of places the server does not know are shown back, cut at 60
  characters: show them as plain text.
- **Spending** is everybody's: each person you invite can use up
  `DESCRIBE_PER_PERSON` texts a day, all together `DESCRIBE_PER_MONTH` a
  month ([what that costs](docs/configuration.md#describe-your-trip)). No API
  key and no agent can.

## API keys

A key opens part of the API, and the MCP server, as the person who made it
([what a key may do](docs/api.md#api-keys)):

- A **read** key reads the person's trips with their prices, the airlines
  they block, and the server's settings and limits.
- A **change** key also adds, changes and checks trips. So it can **use up
  the server's paid searches**: one key in a loop can spend the day's share
  of SerpApi, for everybody on the server. The limits are those of a
  signed-in person ([Price checks](docs/configuration.md#price-checks)); a
  key has no lower one.
- No key reaches passwords, passkeys, other keys, notification URLs, other
  people, Explore, a trip's description or anything of the admin's, and none
  deletes a trip.

The database holds a SHA-256 of each key, and no log line or error carries
one. Revoking a key ends it at once; so do removing its account and
`fpt reset-password`.

An agent reads what it is given, and may be talked into things by a text it
finds elsewhere. Give it a read key unless it should change trips.

## Open connections

A connection that does not send the whole head of a request within 150
seconds is closed, and so is one that stays unused that long between two
requests. A body has a size limit on every address and 30 seconds to arrive,
after which the server answers `408` and closes the connection.

A client that asks and then takes nothing of the answer for 150 seconds is cut
off, where the server runs on Linux, as in the Docker image. So is one that
reads extremely slowly: in our tests, steady readers at up to 300 bytes a
second with the usual buffers, and in some setups at 1 KB a second. From 2 KB
a second up all stayed, so somebody who reads just fast enough can keep a
connection open.

The server does not limit how many connections are open, or how many one
address opens: a limit for all of them would let one visitor use it up and
shut out everybody else, and behind a proxy every visitor has the proxy's
address. When the server can be reached from the internet, put a reverse proxy
in front (it is needed for HTTPS anyway) and set there how many connections
an address may open, and how long a client may take to read an answer.

## What the browser may load

Every page comes with a content security policy
(`server/src/http/content_security.rs`), a second line of defence should the
app ever have an injection bug:

- **Scripts** run only from the app's own files, plus the one inline script
  that sets the theme, named by its hash. No `eval`, no other inline script.
- **Styles** come only from the app's own files, plus two small ones a
  library adds, named by their hashes.
- **Connections** go only to the app and to `tiles.openfreemap.org`, which
  serves the map ([what it sees](#what-leaves-the-server)).
- No other site can show the app in a frame, the app's forms can only be sent
  to the app, and a page cannot hold a plugin or a frame.

The policy does not stop a link or a page change to another site, which can
carry data in its address, requests to the map's host, WebRTC, or a script that
gets into the app's own files. API answers have a policy that allows nothing at
all. There is no setting to loosen either one.

If a reverse proxy adds a policy of its own, the browser applies both: a
stricter one, such as `default-src 'self'`, takes the map away. Leave this
header to the app; a proxy that replaces it takes this protection away.

## Notification URLs

Alerts are sent by the Apprise API next to the app. Each account's
notification URLs tell Apprise where to connect: an ntfy server, an SMTP
host, a Discord webhook. Every account can set its own, invited ones
included, and so can make Apprise send requests from inside your network to
a host and port they choose, with a message they partly control: through the
named services that stay allowed (below), nothing limits which host or port.
Invite only people you trust with that. An API key cannot change them.

Mitigations in place:

- The server refuses the generic webhook schemes (`json`, `xml`, `form`,
  `apprise` and their `s` forms), which post to any URL, and `compose.yaml`
  denies the same plugins in Apprise itself. The named services can still
  point at a self-hosted address, which is how ntfy, Gotify or email are
  used at home.
- Apprise has no published port in `compose.yaml`: only the app reaches it.
- The URLs often contain tokens or passwords. They are stored in the
  database in plain text (whoever reads the database file can read them),
  with a SHA-256 of each in the alerts that are delivered to it. The app
  never logs them and answers them only masked (scheme and 6 hex digits of
  the hash); the Settings screen can replace them but not read them back.

What can still show where:

- **Apprise's log.** Apprise prints the service and its target (an ntfy
  topic, a host and path) when a notification fails, at its `WARNING` level.
  `compose.yaml` sets its `LOG_LEVEL` to `CRITICAL`, so it prints none of
  those. What it still logs is nginx's access line for each call (time,
  client address, `POST /notify`, status; the URLs travel in the body, not
  the path) and its start-up lines. Lowering `LOG_LEVEL` to debug a failure
  brings the targets back into `docker compose logs apprise`; Apprise hides
  passwords and most tokens there, but a topic or a path is the secret
  itself for some services.
- **The services themselves** see the messages: the trip's name, route,
  dates, prices, passengers and airlines and, with `PUBLIC_URL`, the address
  of this server.
