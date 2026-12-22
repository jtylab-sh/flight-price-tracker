# Security

Please report vulnerabilities privately through GitHub: on the repository's
**Security** tab, choose **Report a vulnerability**. Do not open a public
issue.

## Price source keys

`TRAVELPAYOUTS_TOKEN` travels in a request header and `SERPAPI_KEY` as a
query parameter, as SerpApi requires. The server adds the key only to the
request it sends: it is not part of the stored request, the cache key or
any log line, and errors are logged without the request URL. Redirects are
never followed, so a key cannot be carried to another host. Tests check that
the key is not in the error of a failed connection, a refused key or a
redirect whose address carries it.

## Notification URLs

Alerts are sent by the Apprise API next to the app. Each account's
notification URLs tell Apprise where to connect: an ntfy server, an SMTP
host, a Discord webhook. Whoever can change them can make Apprise send
requests from inside your network to a host and port they choose, with a
message they partly control. That is fine for the one admin account this
version has; keep it in mind before giving others an account.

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
- **The services themselves** see the messages: route, dates, prices and,
  with `PUBLIC_URL`, the address of this server.
