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

## Endpoints today

| Method and path | What it does |
|---|---|
| `GET /api/health` | `200 {"status":"ok"}` when the server is up and the database answers. |
| `GET /api/openapi.json` | The OpenAPI description. |
