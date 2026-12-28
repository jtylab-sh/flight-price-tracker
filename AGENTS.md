# Working on this repo

Rules for everyone who changes this code, people and coding agents alike.
`CLAUDE.md` points here.

## What this is

A self-hosted flight price tracker. You add a trip (origins, destinations, a
date window, a trip length range), the server checks prices on an interval and
notifies you through Apprise when a new lowest price shows up.

## Layout

- `server/`: Rust (axum, sqlx with SQLite, tokio). Serves the API under `/api`
  and the built web app as static files. One binary.
- `web/`: React 19 + React Router (data mode) + Vite + strict TypeScript.
- `data/airports.json`: airports with scheduled flights from OurAirports
  (public domain), with the city each one serves, its IATA city code and
  Italian name from OpenTravelData (CC BY 4.0: keep the attribution in the
  file header and the docs). One file for both sides: the server embeds it at
  compile time, the web app loads it as a lazy chunk. Refresh it with
  `node scripts/update-airports.ts` and commit the result.
- `data/airlines.tsv`: the name of each IATA airline code in use and its
  holder's ICAO designator, from OpenTravelData (same license and
  attribution). Server only, embedded at compile time. Refresh it with
  `node scripts/update-airlines.ts`.
- `scripts/`: the data scripts, TypeScript run by Node directly (no build
  step), typechecked in the `web` workflow. The commit hook in `.githooks/`
  stays POSIX sh, so it works without Node.
- `compose.yaml`, `Dockerfile`: how people run it.
- `docs/`: development, architecture, configuration and the API
  (`docs/openapi.json`, generated from the server).

## How a change lands

1. Branch from `main`, open a pull request. The PR title is a Conventional
   Commit (`feat: ...`, `fix: ...`, `chore: ...`); PRs are squash merged and
   the title becomes the commit, which drives the changelog.
2. CI must be green. Branch protection on `main` is not set up yet, so this
   is a rule we follow, not one GitHub enforces.
3. Every PR gets an adversarial review before merge. Nothing is pushed
   straight to `main`.
4. A PR that changes behaviour, configuration, setup or an endpoint updates
   `README.md`, the files under `docs/` and `docs/openapi.json` in the same PR.
   Docs say only what is true on the branch they land with.
5. The README pictures in `docs/images/` come from the `screenshots`
   workflow (see `docs/development.md`, Screenshots): when a screen they
   show changes, run it on the branch and commit the refreshed, resized
   pictures in the same PR.
6. Turn the commit hook on once per clone: `git config core.hooksPath
   .githooks`. It scans staged changes for secrets (betterleaks) and checks
   Rust formatting (rustfmt), so those mistakes do not cost a CI run. Do not
   get past a finding with `--no-verify`: fix it, or for a false alarm add it
   to `.betterleaks.toml` and say why in the PR.

## Before 1.0: no upgrade path

Until 1.0 the app is early and its databases are not upgraded (the README
says so), so nothing is kept only so that an older build's data keeps working:

- Change the schema in place (`server/migrations/0001_schema.sql`); never add
  a migration. ANY edit of that file, a comment or whitespace included,
  makes the server refuse every existing database; delete it and reseed it
  (`scripts/seed.ts`, see `docs/development.md`).
- Remove what is not needed instead of keeping it for compatibility: no
  upgrade code, defaults for older data, or notes about upgrading.

At 1.0 this rule ends and upgrades get a real migration path.

## Code rules (both sides)

- Reuse first. Look for an existing helper, hook, component or type before
  writing one. Extract shared code on the second use, not in advance.
- Small files, one job each. Split a function or component when that makes
  it easier to read; there is no line count for functions, use judgment.
  Lint flags files over 250 lines; fix the code, do not silence the rule.
- Clear names over comments. Comments explain why, never what.
- No speculative abstractions, no dead code, no config for values that never
  change.
- Text we write for people (UI strings, README, docs) never contains em
  dashes or en dashes. Output of `Intl` formatters, such as the en dash in a
  date range, is left exactly as the locale defines it.
- New dependencies need a reason. Check that the project is maintained (last
  release, not last push) before adding it.

## Server rules

- Errors: one `AppError` type that maps to an HTTP status and a JSON problem
  body. No `unwrap` or `expect` outside tests and startup.
- Database: one schema, `server/migrations/0001_schema.sql`, queries checked
  at compile time with sqlx (`.sqlx/` offline data is committed). Every
  user-owned table carries `user_id` from day one. Prices are integers in
  minor units plus a currency code.
- Endpoints that need an account take the `CurrentUser` extractor
  (`auth::current_user`), which answers 401 without a session or a valid
  API key (keys work only where `auth/api_keys/access.rs` lists them;
  elsewhere they get 403), and scope every query to its user id.
  State-changing requests pass a cross-origin check in `http/csrf.rs`; do not
  bypass it.
- Price sources implement one `Provider` trait and declare what they can do.
  Nothing outside `providers/` knows which source answered.
- HTTP API is described with utoipa; the web app's types are generated from
  that description, never written by hand.
- Config comes from environment variables, parsed once at startup into one
  typed struct.

### Logging (server)

- `tracing` is the only logging API. Never `println!`, `eprintln!` or `dbg!`.
- The subscriber is set up once, in `telemetry::init`, and nowhere else.
  Logs go to stderr, so command output on stdout (`fpt openapi`) stays clean.
  `LOG_LEVEL` (default `info`) and `LOG_FORMAT` (`pretty` or `json`; `pretty`
  by default, `json` in the container image) control it.
- Log events, not sentences: a short lowercase message plus structured fields,
  for example `info!(trip_id, provider = "travelpayouts", quotes = n, "price check done")`.
  Do not build messages with `format!`.
- Every request runs inside a span with a request id (tower-http `TraceLayer`);
  background jobs open their own span (`#[instrument]`) with the ids they work
  on. Do not repeat span fields in each event.
- The per-request start and finish events are at `debug`
  (`LOG_LEVEL=info,tower_http=debug` shows them). Server errors (5xx) are
  logged once, at `error`, by `AppError`; only `AppError::Unavailable` (503)
  is left to the code where the service failed.
- Levels: `error` = needs a human, something is broken; `warn` = degraded but
  handled (a source failed and we fell back, a quota ran out); `info` = things
  an operator wants to see (startup, a check finished, an alert was sent);
  `debug` = details for diagnosis; `trace` = wire level.
- Never log secrets: passwords, tokens, API keys, session ids, notification
  URLs. Skip them in `#[instrument(skip(...))]`. The one deliberate
  exception is the first-run setup code (`auth/setup_code.rs`): the log is
  how the operator gets it, and it stops working once setup is done.

## Web rules

- Feature folders: `src/features/<feature>/` holds that feature's routes,
  components, hooks and logic. Shared pieces live in `src/ui/` (components),
  `src/lib/` (pure helpers) and `src/app/` (router, providers, shell).
- Every component is a folder: `components/TripCard/index.tsx` with
  `index.module.css` beside it, plus its own small helpers if it needs them.
  No `components/TripCard.tsx`.
- Styling is CSS Modules plus the design tokens (CSS custom properties). No
  CSS-in-JS, no inline styles except computed values. Dark and light come from
  the tokens (`light-dark()`), not from per-component overrides.
- API calls go through the one client in `src/api` (`api` plus `unwrap`, which
  turns every answer that is not a success into an `ApiError`). Its types are
  generated from `docs/openapi.json` by `pnpm gen:api`; the generated file is
  not committed.
- Server data lives in TanStack Query hooks, one place per resource. App-wide
  state (theme, language) lives in context. The session is the auth status
  query in `src/app/session` (`useUser`, the session actions, the route
  guards), not a context of its own. No prop drilling of server data, no
  copies of it in component state.
- Strict mode and the React Compiler are on. Do not add `useMemo`,
  `useCallback` or `memo` by hand unless a measurement says so.
- All text goes through the message catalogs (English and Italian). Dates,
  numbers, currencies, plurals and lists go through `Intl` with the active
  locale. No hard-coded formats.
- Loading: every route is lazy through the router, with loader and component
  fetched in parallel. Heavy pieces (map, date pickers, language catalogs)
  load on demand behind a skeleton of the same size. Nothing in the first
  paint is lazy. Bundle budgets are enforced in CI with size-limit.
- Accessibility basics are not optional: real buttons and links, labels,
  keyboard access, focus visible, reduced motion respected.
- Logging: use the shared `logger` from `src/lib/logger` (`warn` and `error`,
  one place to change the output). No stray `console.*`; lint forbids it.

## Caching rules

- Hashed assets: one year, immutable. `index.html`: always revalidated.
- API reads of app data that can be large or are polled send ETags and answer
  304 (`docs/api.md`, Conventions, lists them). Answers to reads are `private`,
  all others `no-store`, and the web app lets the browser keep none of them
  (`no-store`), so nobody sees the last person's; only the airline list, the
  same for everyone, is kept a day.
- In the browser, prices stay fresh until the trip's next check; mutations
  invalidate only what they changed.
- Stored prices are the cache for price sources. Trips that share a route
  share one request.

## Tests

- Test logic, keep it small, and put tests where a bug means a missed alert or
  wasted searches: planning price requests, filters, the new-low rule, source
  fallback and caps, date and weekday rules, nearest airports, formatting.
- Server tests run against mocked providers (wiremock). Never call a real
  price source or a paid API in tests.
- No React component tests. Logic that lives in React (hooks, pure functions)
  is tested.
- The browser check (`browser-check/`) uses the app like a person, in
  Firefox and Chromium, and fails on any error the page shows or logs and
  on any request to the app that fails. `docs/development.md` (Browser
  check) lists what the walks cover and what they do not. A change to a
  screen comes with its walk in the same PR: a new page, field, list or
  button is typed into or pressed in a walk, a few keys at a time, the way
  a person would. A unit test fails for a page of the router that has no
  walk in `browser-check/pages.ts`. Few broad walks, no assertions about
  what a page shows.
