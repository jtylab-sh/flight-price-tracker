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

## Price source keys

`TRAVELPAYOUTS_TOKEN` travels in a request header and `SERPAPI_KEY` as a
query parameter, as SerpApi requires. The server adds the key only to the
request it sends: it is not part of the stored request, the cache key or
any log line, and errors are logged without the request URL. Redirects are
never followed, so a key cannot be carried to another host. Tests check that
the key is not in the error of a failed connection, a refused key or a
redirect whose address carries it.

## API keys

A key opens part of the API, and the MCP server, as the person who made it
([what a key may do](docs/api.md#api-keys)):

- A **read** key reads the person's trips with their prices, the airlines
  they block, and the server's settings and limits.
- A **change** key also adds, changes and checks trips. So it can **use up
  the server's paid searches**: one key in a loop can spend the day's share
  of SerpApi, for everybody on the server. The limits are those of a
  signed-in person (50 trips, 10 immediate checks an hour, the monthly cap);
  a key has no lower one.
- No key reaches passwords, passkeys, other keys, notification URLs, other
  people, Explore or anything of the admin's, and none deletes a trip.

The database holds a SHA-256 of each key, and no log line or error carries
one. Revoking a key ends it at once; so do removing its account and
`fpt reset-password`.

An agent reads what it is given, and may be talked into things by a text it
finds elsewhere. Give it a read key unless it should change trips.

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
