# Architecture

One container runs one Rust binary, `fpt`. It serves the JSON API under
`/api` and the built web app for every other path, and keeps its data in one
SQLite file on the `/data` volume.

```
browser ──> fpt (port 8080) ──> SQLite file (/data/fpt.db)
```

## Server (`server/`)

- **HTTP**: axum. `http::app` builds the whole router: the API from
  `http/api.rs`, the web app from `http/static_files.rs`, then the shared
  layers (security headers, request id, tracing).
- **API description**: handlers are annotated with utoipa. The same router
  produces the OpenAPI description, so it cannot drift from the code. It is
  committed as `docs/openapi.json`.
- **Database**: SQLite through sqlx, in WAL mode. Plain SQL migrations in
  `server/migrations` are embedded in the binary and applied at startup.
- **Config**: one clap struct (`config.rs`) read from the environment.
- **Logs**: `tracing`, set up once in `telemetry.rs`, written to stderr.
- **Errors**: one `AppError` type, answered as `application/problem+json`.
- **Accounts** (`auth/`): argon2id passwords, sessions in SQLite (only a
  hash of each token is stored), a `CurrentUser` extractor for endpoints that
  need an account, a per-username sign-in throttle and a cross-origin check
  on writes (`http/csrf.rs`). The first account is created with a one-time
  setup code from the log.

## Airport data (`data/airports.json`)

One file serves both sides. The server embeds it at compile time and parses
it once at startup (a broken file stops the server), for checking airport
codes and naming airports. The web app imports it as its own hashed chunk,
loaded the first time an airport picker opens and cached for a year; search
and "nearest airports" run in the browser, so typing sends no requests and
the position never leaves it. Sources and refresh:
[development.md](development.md#airport-data).

## Web app (`web/`)

React with React Router in data mode, built by Vite into static files with
`.br` and `.gz` copies beside them. The server sends the precompressed copy
the browser accepts.

Caching: hashed files under `/assets` are cached for a year as immutable.
`index.html` and other paths are revalidated on every load (`no-cache`,
`Last-Modified`), so a new deploy shows up on the next page load.

## Container image

Built only in CI from the `Dockerfile`: a Node stage builds `web/dist`, a Rust
stage (cargo-chef, so dependencies are cached as their own layer) builds
`fpt`, and both are copied with the `LICENSE` file into a distroless image
that runs as a non-root user. Both build stages read `data/`. The image's healthcheck runs `fpt healthcheck`.
`compose.yaml` runs it read-only; it writes only to `/data` and `/tmp`.
