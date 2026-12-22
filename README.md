# Flight Price Tracker

Self-hosted flight price tracker. Add a trip, let the server watch the prices,
and get a notification when a new lowest price shows up.

**Status: early.** Version 0.1 is in progress. Trips can be added, checked
and followed in the web app, and new lows are sent as alerts.

## What works today

- One container: a Rust server that serves the web app and a JSON API, with
  its data in a single SQLite file.
- Web app shell in English and Italian, with light and dark themes.
- One account, created on first run, with password sign-in.
- Trips: one or more origin and destination airports, a date window and a
  range of trip lengths, for example Milan (MXP, LIN, BGY) to Madeira between
  1 January and 28 March, 5 to 7 days. Add, edit, pause and delete them in
  the web app; "Use my location" suggests the airports near you.
- A trip page with the best price now (dates, airports, stops and travel
  time each way), the cheapest options with their booking links, the price
  history as a chart, and a "Check now" button.
- A price checker that checks each trip on an interval (6 hours by default)
  through [Travelpayouts](https://www.travelpayouts.com/), keeps the cheapest
  options and a price history, and reuses answers so trips on the same route
  share calls.
- Alerts when a check finds a new lowest price, through
  [Apprise](https://github.com/caronc/apprise) (ntfy, email, Telegram,
  Discord and many more), in English or Italian. Each account sets its own
  notification URLs in Settings and can send a test message.
- Health check and an [OpenAPI description](docs/api.md) of the API.

## Quick start

You need Docker with Compose.

1. Put [`compose.yaml`](compose.yaml) and [`.env.example`](.env.example) in a
   folder. Rename `.env.example` to `.env` if you want to change a setting.
2. While the repository is private, the image is too. Log in to the registry
   with a GitHub token that has the `read:packages` scope:
   `docker login ghcr.io`.
3. Start it:

   ```sh
   docker compose up -d
   ```

4. Open http://localhost:8080 and create the admin account. It asks for a
   setup code, which the server prints to its log:
   `docker compose logs app | grep setup_code`.
5. For alerts, add your [Apprise URLs](https://github.com/caronc/apprise/wiki#notification-services)
   in Settings, for example `ntfy://ntfy.sh/your-topic`, and send a test.
   `compose.yaml` already runs the Apprise API next to the app.

Lost the password? `docker compose exec app /app/fpt reset-password <username>`
prints a new one.

## Configuration

Everything is optional, but without `TRAVELPAYOUTS_TOKEN` no prices are
checked. The settings are environment variables, set in `.env`;
[docs/configuration.md](docs/configuration.md) lists them all.

| Variable | Default | What it does |
|---|---|---|
| `TRAVELPAYOUTS_TOKEN` | none | The price source's API token (free). Without it no prices are checked. |
| `CHECK_INTERVAL_MINUTES` | `360` | Minutes between price checks of a trip. |
| `CHEAPEST_OPTIONS` | `3` | How many of the cheapest options each trip keeps. |
| `DEFAULT_CURRENCY` | `EUR` | Currency of new trips. |
| `APPRISE_URL` | `http://apprise:8000` in `compose.yaml` | The Apprise API that sends alerts. Empty: no alerts. |
| `PUBLIC_URL` | none | The address people open; alerts link to trips only when it is set. |
| `LOG_LEVEL` | `info` | How much the server logs. |
| `LOG_FORMAT` | `json` in the image | `json` or `pretty`. |

## Docs

- [Configuration](docs/configuration.md)
- [Architecture](docs/architecture.md)
- [API](docs/api.md)
- [Development](docs/development.md)

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). Security issues: [SECURITY.md](SECURITY.md).

## Credits

Airport data comes from [OurAirports](https://ourairports.com/data/) (public
domain) and [OpenTravelData](https://github.com/opentraveldata/opentraveldata)
([CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)), selected and
merged by `scripts/update-airports.mjs`.

## License

[AGPL-3.0-or-later](LICENSE)
