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

The defaults of `DATABASE_URL` and `WEB_DIST` match the container image, so
Compose users normally set none of these. If you change `PORT`, change the
port mapping in `compose.yaml` too.

Logs go to stderr.

## Commands

The binary is `fpt`. Without a command it starts the server.

| Command | What it does |
|---|---|
| `fpt healthcheck` | Exits 0 if the server on `PORT` answers on `/api/health`. The image uses it as its Docker healthcheck. |
| `fpt openapi` | Prints the OpenAPI description to stdout. |
| `fpt --help` | Lists the options. |
