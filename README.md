# Flight Price Tracker

A self-hosted flight price tracker. Tell it where you want to go and roughly
when; it watches the prices and notifies you when a new lowest price shows up.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/trip-dark.png">
  <img alt="A trip page for two passengers with filters: the best price now per person and about the total for two, with its dates, flights and booking link, the price history as a chart, and the cheapest options, each with the source that found it" src="docs/images/trip-light.png">
</picture>

**Status: early (0.x).** It runs on a home server for one person or a few:
trips, price checks from three sources (each trip can pick its own, and
shows what each source did), history, alerts and a weekly summary are all
there. More people can join by invite and sign in with a password or a
passkey, and each can let an AI agent work with their trips. The SerpApi
source is written from SerpApi's public documentation and has not been run
against the real service yet.

## Features

- **Flexible trips**: several origin and destination airports, a window of
  dates and a range of trip lengths, for example any 5 to 7 days in six
  weeks. "Use my location" suggests the airports near you. Round trips,
  one-way trips and open jaws (out to Lisbon, back from Porto). An open jaw
  is priced as two one-way tickets, each with its own booking link: it
  works best on short routes with low-cost airlines, and a cached source
  may never have one of its legs.
- **Automatic checks**: every trip is checked on an interval (6 hours by
  default, 1 to 24 hours per trip), and "Check now" is there when you cannot
  wait.
- **Filters**: the most stops, the longest travel time each way, the
  weekdays to leave and come back on, and how many people travel (prices
  per person, with about what the party pays).
- **Airlines you never want**: a list in Settings that applies to every
  trip, plus a switch that leaves out every airline banned in the EU (the EU
  Air Safety List, which the server refreshes every week), on from the
  start.
- **Trips you control**: edit, pause, resume or delete a trip at any time.
- **Best price and history**: each trip shows the cheapest options with
  their dates, flights, stops and travel time, a booking link, and a chart of
  how the best price moved.
- **Three price sources**, chosen per trip, the cheapest answer winning:
  Travelpayouts (free), Google Flights prices through SerpApi within a
  monthly search budget, and Ryanair's own fares. A source that is capped,
  held, rate limited or down is passed over.
- **Alerts through [Apprise](https://github.com/caronc/apprise)**: ntfy,
  email, Telegram, Discord, Matrix and many more, sent when a trip finds a
  new lowest price. Settings has a test button.
- **A weekly summary**: once a week, one message with each active trip's best
  price, how it moved since last week and its lowest so far. Settings can
  send it now to see it.
- **Notifications per trip**: each trip chooses whether it sends new low
  alerts and whether it is in the weekly summary; Settings holds what a new
  trip starts with.
- **Your trips on a globe**: the Trips screen draws every trip as an arc
  from its airports to its destinations; choose one to open the trip.
- **Explore**: where you can go cheaply from your airports in a month, for
  a trip length, ranked and priced on the globe; one destination becomes a
  tracked trip in two clicks (see [Explore](#explore)).
- **Describe your trip**: type what you want in a sentence, and Add trip is
  filled in for you to check and save. A model from Anthropic reads the
  text, with your own API key; without a key it is off and not shown (see
  [what it sends and costs](docs/configuration.md#describe-your-trip)).
- **Light and dark, English and Italian**, on desktop and phone.
- **Small and private**: one container plus the Apprise sidecar, data in one
  SQLite file. As installed, the server contacts one outside host by itself:
  the European Commission's site (`transport.ec.europa.eu`), for the air
  safety list, every 7 days (`SAFETY_LIST_REFRESH_DAYS=0` turns it off).
  Price sources are contacted only once you turn them on:
  `api.travelpayouts.com` (`TRAVELPAYOUTS_TOKEN`), `serpapi.com`
  (`SERPAPI_KEY`) and `services-api.ryanair.com` (`RYANAIR_ENABLED=true`).
  So is `api.anthropic.com` (`DESCRIBE_API_KEY`), for the model that
  [reads a trip you describe](docs/configuration.md#describe-your-trip).
  Alerts go to the Apprise sidecar, which contacts the services in people's
  notification URLs (`APPRISE_URL=`, empty, turns alerts off). The globe's map
  comes from OpenFreeMap, loaded by your browser (see [The map](#the-map)).
- **Accounts by invite**: the first account is the admin, and nobody can
  sign up. The admin invites people with a link that works once, for a week;
  each person sees only their own trips, alerts and settings, and everyone
  shares the server's source budgets. Sign in with a password or a passkey
  (passkeys need `PUBLIC_URL` on https). See
  [People and passkeys](#people-and-passkeys).
- **For AI agents too**: an MCP server in the same container lets Claude, or
  any MCP client, find airports, add and change your trips and read their
  best prices (see [Connect an agent](#connect-an-agent)).
- **An open API**, described in [OpenAPI](docs/api.md), with keys for your
  own scripts.

## How it works

Say you live near Milan and want a week in Madeira this winter.

1. **Add a trip**: from MXP, LIN and BGY to FNC, any dates between two days
   you choose, 5 to 7 days long. That one trip covers every combination of
   airports, departure days and lengths. Filters narrow it down when you
   want: here at most one stop, up to 8 hours each way, leaving on a
   Tuesday, Thursday or Friday, for two people. The same form makes a
   one-way trip (to Lisbon, leaving any day in two weeks) or an open jaw:
   out to Lisbon and back from Porto, 4 to 7 days, priced as two one-way
   tickets.

   <picture>
     <source media="(prefers-color-scheme: dark)" srcset="docs/images/trip-new-dark.png">
     <img alt="The Add trip form with Out to one city, back from another chosen, under Round trip and One way, a sentence that the price is two separate one-way tickets, and the airports: from MXP, LIN and BGY to LIS, back from OPO" src="docs/images/trip-new-light.png" width="600">
   </picture>

2. **It checks the prices** every 6 hours and keeps the cheapest options. The
   first picture shows the best one now (LIN to FNC with TAP, 7 days, €98,
   from Google Flights), the runners-up from Ryanair and Travelpayouts and
   the price history. The Trips screen shows the best price of every trip at
   a glance, and each trip's route on a globe; a trip without a price yet
   (Tokyo, back from Osaka) says so there, and its page says which half the
   last check found ("Way out found, nothing back yet").

   <picture>
     <source media="(prefers-color-scheme: dark)" srcset="docs/images/trips-dark.png">
     <img alt="The Trips screen with four trips: Madeira, a round trip at 98 euros per person; Lisbon, one way at 26 euros; Lisbon and Porto, back from OPO, at 53 euros; Tokyo and Osaka, back from KIX, with no prices yet; beside them a globe with each trip's arcs from Milan" src="docs/images/trips-light.png" width="600">
   </picture>

   The open jaw's best price is two separate tickets, Ryanair both ways:
   Bergamo to Lisbon for €26 and back from Porto for €27, each with its own
   booking link.

   <picture>
     <source media="(prefers-color-scheme: dark)" srcset="docs/images/trip-open-jaw-dark.png">
     <img alt="The open jaw's best price now, 53 euros: outbound BGY to LIS and return OPO to BGY, both direct with Ryanair, two one-way fares combined by this app; a note that these are two separate tickets, 26 euros out and 27 back, and two buttons, Book the way out, 26 euros, and Book the way back, 27 euros" src="docs/images/trip-open-jaw-light.png" width="400">
   </picture>

3. **It tells you when the price drops.** Add a notification address in
   Settings, such as `ntfy://ntfy.sh/your-topic`, and send a test. Saved
   addresses are only ever shown masked.

   <picture>
     <source media="(prefers-color-scheme: dark)" srcset="docs/images/settings-dark.png">
     <img alt="The notification settings with one saved, masked address and the Send a test button" src="docs/images/settings-light.png" width="600">
   </picture>

   When a check finds a price lower than any the trip has seen, you get a
   message like this one (the first price a trip finds sends "Tracking
   started for Madeira: ..." instead):

   ```text
   New lowest price for Madeira: €122

   LIN to FNC
   Out: Tue, Feb 2, 2027
   Back: Mon, Feb 8, 2027
   €122, €14 lower than the previous low of €136
   Wizz Air Malta, out 1 stop, back 1 stop
   Trip: https://flights.example.com/trips/1
   ```

   The trip link needs `PUBLIC_URL`; without it the message ends with the
   booking link instead. Messages are in the language of your account,
   English or Italian.

   Once a week (Mondays at 8:00 by default) you also get one summary of all
   your trips: each best price, how it moved since last week and its lowest
   so far. Each trip chooses which of the two it sends; Settings sets what a
   new trip starts with and has "Send it now" to see the summary straight
   away.

On a phone it is the same app:

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/trip-phone-dark.png">
  <img alt="The trip page on a phone" src="docs/images/trip-phone-light.png" width="260">
</picture>

### Explore

"Where can I go cheaply?" Pick the airports you leave from (Explore starts
with those of your latest trip), a month, a trip length, and if you like a
top price and direct flights only. The cheapest round trip to each
destination is listed, cheapest first, and shown on the globe with its
price; the address keeps the search, so you can bookmark it. Choose a
destination to see the fare (dates, the airport it leaves from, stops,
airline), and "Track this trip" opens Add trip filled in for you to check
and save.

The numbers are Travelpayouts' cached fares: prices that Aviasales users
found over the last days (up to about a week old), not a live search, so a
destination or day nobody searched is missing and a fare may have changed.
The note above the list says when the server asked Travelpayouts for
them. They show where it is worth looking; a tracked trip is what gets checked
properly, against every source it uses. Explore needs Travelpayouts on the
server.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/explore-dark.png">
  <img alt="Explore's cheapest destinations from Milan's three airports for 5 to 7 days next month, ranked, the first one chosen with its fare and the Track this trip button, and beside them a globe with each destination's price" src="docs/images/explore-light.png" width="600">
</picture>

### Airlines you never want

Block airlines by name in Settings and their prices are never shown or
alerted on, in any trip. "Airlines banned in the EU" leaves out every
airline on the EU Air Safety List as well. The server reads the list from
the European Commission's site every week (by default) and uses a new copy
only when it passes its checks (see
[Safety lists](docs/configuration.md#safety-lists)).

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/settings-airlines-dark.png">
  <img alt="Settings, Airlines you never want: easyJet and Wizz Air blocked, a search for wizz offering Wizz Air Malta and Wizz Air UK, and Airlines banned in the EU ticked, covering 53 airlines, with the list's date and when it was last read" src="docs/images/settings-airlines-light.png" width="500">
</picture>

### Where the prices come from

Turn on any of three sources; each trip chooses which to ask (by default
all of them) and shows the cheapest price per day, with the source it came
from. The free sources are asked first and SerpApi last, so its searches go
to the dates the others found cheapest.

- [Travelpayouts](https://www.travelpayouts.com/) (the Aviasales data API,
  free token): a cache of what other people searched recently, not a live
  quote. A price can be hours or days old, and routes or days that few
  people search have gaps or no prices at all.
- [SerpApi](https://serpapi.com/) Google Flights: prices of every airline at
  the time of the search. Searches cost money (the free plan has 250 a
  month), so the server spends them deliberately: at most 3 per check, one
  check per trip a day, and never more than `SERPAPI_MONTHLY_SEARCHES` a
  month or the day's share of what is left. When more trips use it than the
  share covers, each trip waits a little longer for its turn. A trip from
  three Milan airports to Madeira uses about 93 a month. This source is
  written from SerpApi's public documentation and has not been run against
  the real service yet: [what is not confirmed](docs/configuration.md#serpapi-not-confirmed-yet).
  It prices round trips and one-way trips, not open jaws: with SerpApi as
  the only source, the server refuses open jaws.
- Ryanair's fare finder (`RYANAIR_ENABLED=true`, no key): Ryanair fares a
  few hours old. Ryanair sells one-way fares, so a round trip is our
  pairing of two, the cheapest way back within your trip length (an open
  jaw too, as two separate tickets; both from the same source, never one
  from each). Its terms
  allow personal, non-commercial use only.

Every option on a trip says which source found it and how long ago. When
the server has more than one source, the trip page lists what each one did
in the last check (answered, skipped and why, held after errors, or
failed), and Add and Edit trip let a trip ask only some of them. The
admin's Settings show each source, on or off and why, its limits, and the
SerpApi searches used this month and today. Sources are turned on with
environment variables only (see [Configuration](#configuration)).

<p>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/trip-new-sources-dark.png">
    <img alt="The Add trip form on a phone with Price sources set to Only the ones I pick: Ryanair and Travelpayouts ticked, Google Flights via SerpApi left out; below, the trip's notifications, New lowest price and Weekly summary, both ticked" src="docs/images/trip-new-sources-light.png" width="260">
  </picture>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/settings-sources-dark.png">
    <img alt="Settings, Price sources: all three on, SerpApi with up to 5 searches a month and, for the admin, 1 of 5 used this month and 1 of 1 today" src="docs/images/settings-sources-light.png" width="500">
  </picture>
</p>

### People and passkeys

Nobody can sign up: the admin opens Settings, People, and creates an
invite. Its link is shown once, with a copy button, and works once, for
a week; the person who opens it chooses a username and a password and
lands on their own, empty Trips. Each account has its own trips, alerts,
blocked airlines and settings. The price sources are the server's:
everyone can choose among them for a trip, and only the admin sees how
much of their budgets is used. Only the admin sees the accounts and the
invites, and can revoke an invite or remove another account with
everything of it.

Anyone can add passkeys in Settings, to sign in with a fingerprint, a
face or the screen lock instead of the password, from the "Sign in with
a passkey" button or the browser's own suggestion in the username field.
Removing a passkey signs out every other session of the account.
Passkeys need `PUBLIC_URL` set to the app's `https` address (see
[Configuration](#configuration)); without it, Settings says so and
passwords work as before.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/people-dark.png">
  <img alt="The People screen: the accounts demo, the admin, and guest, which has a Remove button; under Invites, a new invite link shown once with Copy invite link and when it stops working, and two pending invites, each with Revoke" src="docs/images/people-light.png" width="500">
</picture>

## Quick start

You need Git and Docker with Compose 2.24 or later. There is no public
image to download yet, so for now you build it from the source; a published
image will follow.

1. Get the source, build the image and make your settings file:

   ```sh
   git clone https://github.com/jtylab-sh/flight-price-tracker.git flights
   cd flights
   docker build -t ghcr.io/jtylab-sh/flight-price-tracker:edge .
   cp .env.example .env
   ```

   Compose uses the image you just built, because the name and tag after
   `-t` are exactly those on the `image:` line of `compose.yaml` and Compose
   downloads an image only when this machine does not have it. So keep the
   two the same, and do not run `docker compose pull` or
   `docker compose up --pull always`: they ask for the image that is not
   public and fail. The first build takes a while.

   This builds the latest `main`; for a
   [release](https://github.com/jtylab-sh/flight-price-tracker/releases),
   run `git checkout vX.Y.Z` before `docker build`.
2. Get a free API token from [Travelpayouts](https://www.travelpayouts.com/)
   (sign up, then Profile, API token) and set it in `.env`:

   ```sh
   TRAVELPAYOUTS_TOKEN=your-token
   ```

   For Google Flights prices add `SERPAPI_KEY` and, if you like,
   `RYANAIR_ENABLED=true`. Without any of the three the app runs, but no
   prices are checked (see [Where the prices come from](#where-the-prices-come-from)).
3. Start it:

   ```sh
   docker compose up -d
   ```

   This runs the app (a few MB of memory) and the Apprise API that sends the
   alerts (about 150 MB). Only the app publishes a port, 8080: plain HTTP, on
   every network interface of the machine. Anyone on your network can reach
   it, and passwords cross the network unencrypted. To use it beyond this
   machine or a network you trust, put a reverse proxy with HTTPS in front
   ([Security](SECURITY.md#open-connections)) and set `PUBLIC_URL` as below.
4. Open http://localhost:8080 and create your account, the admin. It asks
   for a one-time setup code that the server prints to its log:

   ```sh
   docker compose logs app | grep setup_code
   ```

5. Add a trip. For alerts, open Settings and add one or more
   [Apprise URLs](https://github.com/caronc/apprise/wiki#notification-services),
   one per line, for example `ntfy://ntfy.sh/your-topic` or
   `mailto://user:password@example.com`, then send a test.

Set `PUBLIC_URL` to the address you open the app at (for example
`https://flights.example.com`), so alerts can link to the trip and passkeys
work (they need an https address with a host name, and stay tied to it);
behind a reverse proxy that rewrites the `Host` header it is needed for
sign-in too.
If the app does not come up, `docker compose logs app` says which setting is
wrong ([When the server does not start](docs/configuration.md#when-the-server-does-not-start)).
Lost the password? `docker compose exec app /app/fpt reset-password <username>`
prints a new one; it also signs the account out everywhere and removes its
passkeys and API keys.

To update, get the new source (`git pull`, or `git fetch` and `git checkout`
of the new tag if you run a release), then run the same `docker build` and
`docker compose up -d` again.

Before 1.0 databases are not upgraded: when a new version changes the
schema, the app stops at start, logs the database file and keeps
restarting. Delete the database (trips, history and accounts go with it),
then open the app and create your account again with the new setup code:

```sh
docker compose stop app
docker run --rm -v flights_data:/data alpine \
  rm -f /data/fpt.db /data/fpt.db-wal /data/fpt.db-shm
docker compose up -d
```

With a folder mounted at `/data` instead of the volume, `rm -f` those three
files in it. `scripts/seed.ts` fills a development or demo server with demo
trips ([Wipe and reseed](docs/development.md#wipe-and-reseed)); it is not
for a real install.

To back up, stop the app and copy its volume, named after the folder
(`docker volume ls` shows it), here `flights_data`:

```sh
docker compose stop app
docker run --rm -v flights_data:/data:ro -v "$PWD":/backup alpine sh -c \
  'umask 077 && rm -f /backup/fpt-backup.tgz && tar czf /backup/fpt-backup.tgz -C /data .'
docker compose start app
```

The file holds everything, notification URLs with their passwords and tokens
included. On Linux it belongs to root and only root can read it; keep copies
of it just as private.

## Connect an agent

Claude, or any client that speaks MCP over HTTP, can work with your trips:
"add a trip from Milan to Madeira, 5 to 7 days, any time in February, and
tell me the best price". It acts as you, with a key you make for it.

1. **Make a key.** In Settings, API keys, give it a name and choose what it
   may do: read trips and prices, or also add, change and check trips. The
   key, which starts with `fpt_`, is shown only this once: the server keeps
   a hash.
2. **Connect.** The same section has the address and this command for Claude
   Code, to copy; put your key in it:

   ```sh
   claude mcp add --transport http --scope user flights \
     https://flights.example.com/api/mcp \
     --header "Authorization: Bearer fpt_your-key"
   ```

   Any other client needs the same two things: the address with `/api/mcp`
   at the end, and that header. A client that can only sign in with OAuth
   cannot connect: there is no OAuth before 1.0.
3. **Ask.** The agent finds the airports, adds the trip and, once its first
   check is done, a minute or two later, reads the prices. The trip is in the
   app like any other.

An agent sees only your trips, and cannot delete one, read or change your
notification addresses, or do anything an admin does, even with an admin's
key. Treat a key like a password, and use https outside your own machine:
over plain http anyone on the way can read it. To take one back, press
Revoke next to it in Settings: it stops working at once. What each kind may
call: [docs/api.md](docs/api.md#api-keys).

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/settings-api-keys-dark.png">
  <img alt="Settings, API keys: two keys, Claude, which reads, adds, changes and checks trips, and Home dashboard, which reads trips and prices, each with Revoke; the form for a new key; under Connect an agent, the MCP address and the command for Claude Code" src="docs/images/settings-api-keys-light.png" width="500">
</picture>

## Configuration

Every setting is an optional environment variable in `.env`. The common
ones:

| Variable | Default | What it does |
|---|---|---|
| `TRAVELPAYOUTS_TOKEN` | none | Travelpayouts API token (free). Without a price source no prices are checked. |
| `SERPAPI_KEY` | none | SerpApi key, for Google Flights prices (not yet run against the real service). |
| `SERPAPI_MONTHLY_SEARCHES` | `250` | SerpApi searches the server may spend in a month (UTC). |
| `RYANAIR_ENABLED` | `false` | Ask Ryanair's fare finder too. Personal, non-commercial use only. |
| `CHECK_INTERVAL_MINUTES` | `360` | Minutes between checks of trips that do not choose their own interval. |
| `CHEAPEST_OPTIONS` | `3` | How many of the cheapest options each trip keeps. |
| `DEFAULT_CURRENCY` | `EUR` | Currency of new trips. |
| `SAFETY_LIST_REFRESH_DAYS` | `7` | Days between reads of the EU Air Safety List from the European Commission's site; `0` for never. |
| `APPRISE_URL` | `http://apprise:8000` in `compose.yaml` | The Apprise API that sends alerts. Empty: no alerts. |
| `PUBLIC_URL` | none | The address people open; alerts link to trips, and passkeys work, only when it is set (passkeys: https). |
| `DIGEST_WEEKDAY`, `DIGEST_HOUR` | `monday`, `8` | When the weekly summary goes out, in the server's time zone (`TZ`, for example `Europe/Rome`; UTC by default). |
| `LOG_LEVEL` | `info` | How much the server logs. |

All of them, with how checks and alerts behave:
[docs/configuration.md](docs/configuration.md).

### The map

The globe on the Trips and Explore screens is drawn by your browser with map data from
[OpenFreeMap](https://openfreemap.org) (`tiles.openfreemap.org`): the
browser, not the server, downloads the map's style, tiles and fonts from
there, so OpenFreeMap sees your IP address, which part of the world the
globe shows and the address you open the app at, which browsers send along
(the `Origin` header, without the page). It gets nothing else: no trips, no
account, no key. When it
cannot be reached (offline, blocked by a firewall or an ad blocker) the
screens show a plain disc instead of the map and work as before.

## Docs

- [Configuration](docs/configuration.md): settings, price checks, alerts,
  first run and sign-in, commands.
- [Architecture](docs/architecture.md): how the server and the web app work.
- [API](docs/api.md): conventions and endpoints; the spec is
  [docs/openapi.json](docs/openapi.json).
- [Development](docs/development.md): running it locally, checks, CI,
  screenshots, releases.

## Contributing

Issues and pull requests are welcome. Start with
[CONTRIBUTING.md](CONTRIBUTING.md) and [AGENTS.md](AGENTS.md), the rules for
people and coding agents alike. Security issues:
[SECURITY.md](SECURITY.md).

## Credits

Airport data comes from [OurAirports](https://ourairports.com/data/) (public
domain) and [OpenTravelData](https://github.com/opentraveldata/opentraveldata)
([CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)), selected and
merged by `scripts/update-airports.ts`. Airline names come from
OpenTravelData too, selected by `scripts/update-airlines.ts`. The EU Air
Safety List comes from the
[European Commission](https://transport.ec.europa.eu/transport-themes/eu-air-safety-list_en),
read by the server from the Commission's site (see
[Safety lists](docs/configuration.md#safety-lists)); the version in the
Official Journal of the European Union is the only authentic one. The globe
is drawn with [MapLibre GL JS](https://maplibre.org) (BSD-3-Clause) on
[OpenFreeMap](https://openfreemap.org) tiles, &copy;
[OpenMapTiles](https://www.openmaptiles.org), map data &copy;
[OpenStreetMap](https://www.openstreetmap.org/copyright) contributors; the
globe shows this credit too.

## License

[AGPL-3.0-or-later](LICENSE)
