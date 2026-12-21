# API

The HTTP API lives under `/api`. Its description is generated from the server
code (utoipa) and committed as [`openapi.json`](openapi.json) (OpenAPI 3.1).
CI fails when the committed file differs from what the server generates. A
running server also serves it at `/api/openapi.json`.

To read it, open `docs/openapi.json` in any OpenAPI viewer or editor.

## Conventions

- Errors are `application/problem+json` (RFC 9457) with `title`, `status` and
  `detail`.
- Every response carries an `x-request-id` header. The same id is on the
  server's log lines for that request.
- API responses are `Cache-Control: private`.
- Sign-in sets a session cookie (`__Host-fpt_session` over HTTPS,
  `fpt_session` over plain HTTP; see [configuration.md](configuration.md)).
  Endpoints that need it say so with the `session` security scheme and answer
  `401` without a valid session.
- Requests that change something (`POST`, `PATCH`, `PUT`, `DELETE`) are
  refused with `403` when a browser sends them from another site's page
  (`Sec-Fetch-Site`, or `Origin` against `Host` and `PUBLIC_URL`).

## Endpoints today

| Method and path | What it does |
|---|---|
| `GET /api/health` | `200 {"status":"ok"}` when the server is up and the database answers. |
| `GET /api/openapi.json` | The OpenAPI description. |
| `GET /api/auth/status` | Whether the first account still has to be created, and who is signed in. |
| `POST /api/auth/setup` | Creates the admin account with the setup code from the log, and signs it in. |
| `POST /api/auth/login` | Signs in with username and password. |
| `POST /api/auth/logout` | Ends this browser's session. |
| `PATCH /api/me` | Changes the signed-in account's language. |
