# Development

Read [`AGENTS.md`](../AGENTS.md) first: it has the rules every change follows.

## Layout

| Path | What it is |
|---|---|
| `server/` | Rust server (axum, sqlx, SQLite). Builds the `fpt` binary. |
| `web/` | React web app (Vite, strict TypeScript). |
| `data/airports.json` | The airport list. The server embeds it, the web app loads it on demand. |
| `data/airlines.tsv` | Airline names by IATA code. The server embeds it. |
| `data/safety-lists/` | The airlines on each official safety list, one file per list. The server embeds them. |
| `scripts/` | `update-airports.ts` and `update-airlines.ts`, which rebuild those files, and their shared helpers; `seed.ts` and its data, `demo.ts`. TypeScript that Node runs directly. |
| `screenshots/` | The Playwright script that takes pictures of the web app, run in CI. |
| `browser-check/` | The walks of the browser check: Playwright, run in CI on pull requests. |
| `docs/` | These docs and `openapi.json`. |
| `Dockerfile`, `compose.yaml`, `.env.example` | The container image and how people run it. |
| `.github/workflows/` | CI, image builds and releases. |

## Requirements

- Rust through rustup. `server/rust-toolchain.toml` pins the version, and
  rustup installs it on the first `cargo` command.
- Node, the version in `web/.node-version`, and pnpm, the version in
  `packageManager` in `web/package.json`.

## Run it locally

Server, from `server/`:

```sh
DATABASE_URL=sqlite://fpt.db WEB_DIST=../web/dist cargo run
```

Web app, from `web/`, in a second terminal:

```sh
pnpm install
pnpm dev
```

The Vite dev server proxies `/api` to `localhost:8080`. To have the Rust
server serve the web app instead, run `pnpm build` and open
`http://localhost:8080`. All settings: [configuration.md](configuration.md).

Prices need a price source: a Travelpayouts token in `TRAVELPAYOUTS_TOKEN`,
a SerpApi key in `SERPAPI_KEY` (each search costs one of your plan's), or
`RYANAIR_ENABLED=true`. To try the checker without any, point
`TRAVELPAYOUTS_BASE_URL` at a fake source that answers
`GET /aviasales/v3/grouped_prices` like
`server/tests/fixtures/travelpayouts/grouped_prices.json` (a real answer)
and set any token. `RYANAIR_BASE_URL` and `SERPAPI_BASE_URL` do the same
for the other two sources, with the answers in their fixture folders, and
`screenshots/fake-sources.ts` is a fake for all three, and at `/model` for the
model that reads texts (`DESCRIBE_BASE_URL`, with any `DESCRIBE_API_KEY`): it
knows the few in `screenshots/fake-model.ts`. Server tests never
call a real model or price source: they run each provider against wiremock with
the files in `server/tests/fixtures/` (Travelpayouts: a real answer;
Ryanair: real answers, trimmed; SerpApi: written from its documentation,
never called).

## Wipe and reseed

Before 1.0 a database is never upgraded: the schema
(`server/migrations/0001_schema.sql`) is edited in place, and the server
refuses to start on a database made from another version of it, naming the
file. Any edit of that file counts, a comment or whitespace included.
Delete the
database and seed it again:

```sh
rm -f server/fpt.db server/fpt.db-wal server/fpt.db-shm
# start the server, then, with the setup code from its log:
FPT_USERNAME=me FPT_PASSWORD='a long password' FPT_SETUP_CODE=... \
  node scripts/seed.ts
```

`scripts/seed.ts` talks to the running server's API (`FPT_URL`,
`http://localhost:8080` by default, no path): it creates the admin on a
fresh server (or signs in), saves the addresses in `FPT_NOTIFICATION_URLS`
(Apprise URLs separated by spaces, optional) and adds the demo trips the
account does not have by name, their dates counted from today. A trip of
a type no source of the server prices (the open jaw, with only SerpApi
configured) is skipped with a line saying so; any other refusal stops it.
Running it again adds nothing; it saves the addresses again, which clears
their last failure. It is for development and demo servers.
The trips are in `scripts/demo.ts`; the screenshots add the same Madeira,
one-way and open jaw trips. For
prices without a real source, run
`node screenshots/fake-sources.ts` and point the server at it as the
`screenshots` workflow does.

## Checks

These are the commands CI runs.

| Where | Commands |
|---|---|
| `server/` | `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings`, `cargo test --locked`, `cargo deny check` |
| `web/` | `pnpm lint`, `pnpm typecheck`, `pnpm test`, `pnpm build`, `pnpm build:measure && pnpm size`, `pnpm check:release` |
| `browser-check/` | `pnpm typecheck`, `pnpm walk` (needs a running, seeded server: see [Browser check](#browser-check)) |

The web commands first run `pnpm gen:api`, which writes the API types to
`web/src/api/schema.d.ts` from `docs/openapi.json`. The generated file is not
committed.

### Commit hook

`.githooks/pre-commit` runs two cheap checks before each commit, so they do
not cost a CI run. Turn it on once per clone:

```sh
git config core.hooksPath .githooks
```

- **Secrets**: [betterleaks](https://github.com/betterleaks/betterleaks)
  scans the staged changes. A false alarm goes in `.betterleaks.toml` (a
  path) or gets a `betterleaks:allow` comment on its line.
- **Rust formatting**: `rustfmt --check` on the server, the same result as
  `cargo fmt --check`. It needs only `rustfmt`, so it also works on a machine
  that has no `cargo`. Use the `rustfmt` of the Rust version pinned in
  `server/rust-toolchain.toml` (rustup picks it by itself); another version
  can format differently, and CI has the last word.

A tool that is not installed is skipped with a note. The hook does not
replace CI: tests, Clippy, the SQL query data and the OpenAPI file are
checked only there.

## SQL query data (`server/.sqlx`)

Queries are checked at compile time by sqlx's macros. With `DATABASE_URL` set
they check against that database; without it they read `server/.sqlx`, which
is committed so the image and contributors without a database can build. After
changing a query or the schema, refresh it:

```sh
cd server
rm -f dev.db && sqlite3 dev.db < migrations/0001_schema.sql
rm -rf .sqlx && mkdir .sqlx
DATABASE_URL=sqlite://dev.db SQLX_OFFLINE_DIR=$PWD/.sqlx cargo check --all-targets
```

Without Rust, let CI do it: the `server` workflow builds the database from the
schema, fails when `.sqlx` is out of date and uploads the fresh files as
the `sqlx` artifact (`gh run download <run id> -n sqlx -D server/.sqlx`).

## OpenAPI file

`docs/openapi.json` is generated from the server and committed. When you
change an endpoint, refresh it in the same pull request:

```sh
cd server && cargo run --quiet -- openapi > ../docs/openapi.json
```

Without Rust, let CI do it: when the file is out of date, the `server`
workflow fails and uploads the fresh file as the `openapi` artifact.

```sh
gh run download <run id> -n openapi -D docs
```

Then commit `docs/openapi.json`.

## Airport data

`data/airports.json` lists the airports with scheduled flights: code, name,
the city each one serves (English and Italian name, IATA city code such as
MIL), country, position and size. It is the only copy
([how both sides use it](architecture.md#airport-data-dataairportsjson)).

Refresh it every few months, or when an airport is missing, with plain Node:

```sh
node scripts/update-airports.ts
```

The script downloads both sources, checks the result (row by row, counts, a
few known airports) and rewrites the file. The same sources give the same
file, so the diff shows only real changes. Commit it; the `server`, `web` and
`image` workflows run again.

Sources:

- [OurAirports](https://ourairports.com/data/): airports, positions, sizes
  and search keywords. Public domain.
- [OpenTravelData](https://github.com/opentraveldata/opentraveldata),
  `optd_por_public.csv`: the city each airport serves, its IATA code and its
  Italian name. Licensed
  [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/); the script
  selects these fields and merges them with OurAirports. Keep this credit
  here, in the README and in the file header.

## Airline names

`data/airlines.tsv` holds one line per two character IATA airline code in
use today: the code, the name and the ICAO designator of the code's holder
(empty when it has none), tab separated. The server embeds it at compile
time (`server/src/airlines.rs`) and maps the safety lists, which name
airlines by ICAO designator, through it. It comes from OpenTravelData's
`optd_airlines.csv` (CC BY 4.0, credited in the file header and the README).
Refresh it when the airport data is refreshed, or when a name is missing or
wrong:

```sh
node scripts/update-airlines.ts
```

The script keeps the airline records (key `air-`, not booking systems or IT
services) in service today (no end date passed, not retired), strips legal
forms from the end of names ("Lufthansa City Airlines GmbH" becomes
"Lufthansa City Airlines"), renames the few brands that rule cannot derive
(`RENAMES` in the script: DY and D8 are "Norwegian"), refuses names with a
comma, and checks a few known codes. IATA codes are reused, and a few are held by two carriers at once;
the script then prefers a passenger carrier over cargo and the rest,
then the one with more flights, then the most recent holder, then the record
key. The same source on the same day gives the same file. Commit it; the
`server` and `image` workflows run again.

## Safety lists

The server keeps each official safety list in the `safety_lists` table and
refreshes it from the official file itself (what it contacts, how often, the
checks and how to turn it off: [configuration](configuration.md#safety-lists)).
`data/safety-lists/<id>.tsv` is the copy bundled with a release: what a new
database starts with, and what replaces an older stored list. It holds the
airlines the list bans that have an IATA code (code, name as the list
prints it, state), sorted by code; the header gives the official page, the
file's date and the sheet's counts, which the first refresh is held
against. Today there is one list, `eu`: Annex A of the EU Air Safety List
(airlines banned outright; Annex B, airlines restricted to some aircraft,
is not used).

The code is in `server/src/safety_lists/`: `page.rs` finds the file's link
and date on the page, `sheet.rs` bounds the file and reads the sheet with
calamine cell by cell, `validate.rs` turns a download into a checked list
or a `Rejection`, `store.rs` keeps the table, `refresh.rs` runs the downloads.
Each ICAO designator maps to the IATA code whose holder today has it, as
`data/airlines.tsv` says; a code reused by another airline is never taken.
Airlines without an ICAO designator or an IATA code are left out: the
price sources name airlines by IATA code only. The tests write small Excel
files and check every rejection; none touches the network.

Refresh the bundled copy before a release when the EU has published a new
list (two or three times a year), and after refreshing `data/airlines.tsv`:

```sh
cd server
cargo run --quiet -- safety-list-seed eu > /tmp/eu.tsv && mv /tmp/eu.tsv ../data/safety-lists/eu.tsv
```

It downloads the official file and runs the same checks as the server,
against the bundled copy; a failed check exits with the reason and the old
file stays. Read the diff before committing it. If one of the
list's `landmarks` really leaves the list, drop it from `Official` in
`safety_lists/mod.rs`.

A second list is one more seed file, a variant of `SafetyListId` with its
two `match` arms and an `Official` (page, sheet, header texts, landmarks;
a reader of its own if its format is not an Excel sheet like the EU's),
and its name and link text in both web catalogs (`airlines.listNames`,
`airlines.listLinks`). Other lists, as checked in
December 2026: the UK Air Safety List is a gov.uk web page that names
airlines without ICAO designators and bans some countries as a whole, so
it cannot be mapped reliably; the US FAA rates countries' aviation
authorities (IASA), not airlines; ICAO audits states and publishes no list
of airlines.

## CI

`server`, `web`, `browser-check`, `image` and `secrets` run on pull requests and again on
`main` after the merge; `release` runs on `main` only. Third-party actions are
pinned by commit, and each job gets only the permissions it needs.

| Workflow | Runs when | What it does |
|---|---|---|
| `server` | `server/`, `data/` or `docs/openapi.json` changes | Format, clippy, tests, `.sqlx` and OpenAPI checks, cargo-deny. |
| `web` | `web/`, `data/`, `screenshots/`, `scripts/`, `browser-check/*.ts`, `docs/openapi.json` or `server/src/http/content_security.rs` changes | Lint, type check (with the screenshot script and the data scripts), tests, build, size budgets, and that a one-line change leaves the libraries' files as they are (`web/build/checkRelease.ts`). |
| `image` | Pull requests: what the build depends on changes (`Dockerfile`, `.dockerignore`, `data/`, the image workflow, `server/Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml` or `build.rs`, `web/package.json`, `pnpm-lock.yaml`, `pnpm-workspace.yaml` or `.node-version`), or the quick start does (`README.md`, `compose.yaml`, `.env.example`). `main`: what the build depends on, `LICENSE`, `docs/openapi.json`, `server/` or `web/` | Pull requests: builds the image with no registry login and checks that it starts healthy read-only, logs the setup code, serves the API and the web app, then runs the README's quick start with it through Compose (a step fails when the README no longer has the command it runs). Source changes alone are covered by `server` and `web`. `main`: pushes `edge` and `sha-<commit>`. |
| `browser-check` | `web/`, `server/`, `data/`, `scripts/`, `browser-check/`, the fake price sources, `screenshots/map-host.ts` or `docs/openapi.json` changes | Walks the app in Firefox and Chromium, see [Browser check](#browser-check). |
| `secrets` | always | TruffleHog scans the new commits for leaked credentials. |
| `release` | every push to `main` | release-please, see below. |
| `screenshots` | on demand | Pictures of every screen, see [Screenshots](#screenshots). |

Branch protection on `main` is not set up yet, so "CI green before merge" is
a rule we follow, not one GitHub enforces.

A newer push to a pull request cancels its older runs. Every push to `main`
gets its own run.

The images this project publishes are built only in CI. Build layers are
cached in the GitHub Actions cache, written from `main` and releases only.

### arm64

Releases are built for amd64 and arm64, each on a native runner (no
emulation). Pull requests and `main` build amd64 only, for now
([still open](#the-public-repository)). To build arm64 on `main` too, change
the `include:` line of the `build` job in `.github/workflows/image.yml` to
always use the two-runner list.

## Browser check

Unit tests cover logic, and the screenshots show screens, but neither uses
the app the way a person does. The `browser-check` workflow does: it
builds the server (debug, its dependencies from the `server` workflow's
cache) and the web app of the pull request, starts the server with the
fake price sources of the screenshots, seeds it with `scripts/seed.ts` and
runs the walks in `browser-check/`. Each walk runs in Firefox and in
Chromium, at a desktop (1280 by 800) and a phone (390 by 844) size:

- `add-trip.walk.ts`: Add trip, its notification defaults answered last,
  filled in key by key; airports picked by mouse and by keyboard, a list
  closed with Escape, a chip removed; "Use my location" refused and allowed;
  each kind of trip; days typed and picked on the calendar; saved. Then the
  trip's page: Check now, Pause, Resume, Delete cancelled and confirmed.
  Opened once more without the notification defaults, which are refused,
  and without the airport list: Try again.
- `describe-trip.walk.ts`: "Describe your trip" on Add trip, with the fake
  model: an empty text refused, one typed key by key, read once though the
  button is pressed twice, saved. A text that leaves things out, then another
  while something is typed in the form. A model that fails, a text without a
  trip, no readings left, offline. A text read after a refused save, during
  one, and after the page was left; the button pressed twice at once. A
  session that ends while a text is read: the same person finds it, someone
  else does not.
- `edit-trip.walk.ts`: from the list to a trip that comes back from another
  city, its edit form, saved. Then a long list that fails once: Try again,
  its last trip, back to the same place, "Skip to content" on another page,
  a page opened by its address. Then a trip's Check now refused and accepted,
  and Pause after the trip was deleted elsewhere.
- `explore.walk.ts`: the globe on Trips, until its worker asks for a tile of
  the map; Explore, another month, a destination chosen, "Track
  this trip", and Cancel back to Explore; the price source down for a while,
  Try again. The globe zoomed in by keyboard until it asks for the map's icon
  sheet, which it must not do while it opens; the sheet failing twice, asked
  for again with a pause in between, then drawn. An airport typed while the
  trips, refused at first, are read again.
- `settings.walk.ts`: Settings, an airline blocked and unblocked, the theme
  switch, dark, Italian and back. Then someone who is not the admin: sent
  from People to Settings, a notification address saved after an empty one
  was refused and then removed, the passkeys part failing to download,
  Reload, its list failing, Try again, sign out.
- `saves.walk.ts`: the same account changed on another device meanwhile.
  Settings: airlines, safety lists and choices changed on both sides, reads
  that arrive after a save; blank notification addresses refused, an
  address typed while another is saved, a passkey's name sent twice. Edit
  trip, opened from an old copy and changed elsewhere again while open: all
  edits kept, numbers out of range and an airport nobody picked said on
  Save, changes that do not fit together, a refusal no field can show.
- `leaving.walk.ts`: pages left while an edit, a deletion or a new trip is
  being saved, and from one trip straight to another; Enter held down on Add
  trip and on Edit trip; Explore: a long list in a low window, and a search
  left behind.
- `invite.walk.ts`: an invite the server refuses, then two others opened in
  the same tab, a reload, the last one used to make an account; an invite
  opened by someone signed in, who goes to Trips, then signs out to use it.
- `passkeys.walk.ts`: a passkey added, renamed and removed in Settings;
  signing out while the sign-in page is slow to come; signing in with the
  button and with the browser's suggestion; the suggestion kept open for
  minutes and made again after a closed prompt, one at a time, none once
  signed in.
- `api-keys.walk.ts`: an API key made (sent twice at once, and again on a
  slow answer), copied, used and put away without a trace of its secret,
  another revoked while it is shown, the first listed without its secret
  after a reload and revoked by keyboard, the command for an agent copied,
  one revoked here and elsewhere, and one key too many refused, with the key
  on screen kept until it is revoked elsewhere. Then a key made before the
  list has come, which must not hide it, and a session that ends while a key
  is made, or shown: neither the page, nor what React keeps on its elements,
  nor (in Chromium) a snapshot of its memory has the key any more, the same
  person is told, someone else finds nothing of it. A key whose answer gets
  lost, before the list has come or while it is late, is listed, to revoke,
  and the warning stays until then. A page that shows a key and is kept by the
  browser (as in `kept.walk.ts`): covered, there again for its person, and the
  key thrown away once the session is over.
- `people.walk.ts`: invites made, copied, used or revoked elsewhere while the
  page is open (the focus stays away from the next one's Revoke), revoked by
  keyboard; an account removed, after Cancel. Revoke pressed on an invite
  that was already gone.
- `pages.walk.ts`: every signed-in page in Italian, a page that does not
  exist and a trip that does not exist; then the app opened at `/`, which
  must ask for the trips before the server has said who it is.
- `sign-in.walk.ts`: signed out, sign-in typed in, sign out.
- `session.walk.ts`: a link opened signed out; a session that ends while Edit
  trip is filled in, then the same person signs in, and then someone else; a
  save answered after the session ended; signing out and in as someone else in
  a second tab during a slow save, and while the first tab still loads, over a
  line that holds its question of who is signed in (`line.ts`); a session that
  ends unheard while a tab loads; the same person signing in elsewhere while a
  link loads; another person by the time a page has to ask again who is signed
  in; a change of account that no tab tells about; signing out while a save
  and a part of Settings are late; the same and the next person after a
  sign-out whose answer got lost, and going back to the last one's pages, in
  the app, past another site and to a link that had started over, also one left
  before it had loaded again; that the browser keeps no answer. Not covered: a
  tab that the browser restores when it starts, and Back to a page it kept whole
  in memory (below).
- `kept.walk.ts`: a trip and a half filled form that the browser kept whole
  and brings back: left again before the server's answer, the session over
  meanwhile; two questions out at once; the server away, "Try again" by
  keyboard, back online, and left once more; left from a half filled field,
  and once more at the sign-in in front of it; left while the code of sign-in
  loads, then the same person signs in, there or in another tab, or someone
  else; that code never comes; a trip that arrives under the cover; left
  before the app is drawn, also when its words fail to come. Two of them drop
  what Firefox drops of a page it puts away. The browser's part is played by the
  walk (below).
- `accessibility.walk.ts`: in emulated high contrast (`forced-colors`), a
  radio, a box, a part of a day and days of the calendar look different once
  chosen, a day that is over from one to come, and the calendar and a dialog
  have an edge; a dialog with a long name keeps its buttons in a narrow window;
  the calendar's first and last day show the focus; Delete's dialog
  on a trip is described by its text and, in a window as small as 400% zoom
  makes it, scrolls to its buttons by keyboard and by wheel. What a screen
  reader is given to say, once each: Edit trip, that saving clears the prices
  and that no notification is left; Settings, an address refused and saved, a
  test that failed, a default saved, a summary sent, "Remove all" refused and
  then done, and nothing for an alert that failed before. Some of it is said
  while a list is open or closes: another number of stops or kind of trip, no
  notification left (by touch), a place the browser refuses, and the answers in
  Settings; or behind a dialog: a check requested. All of it is said from one
  place outside the page (`#announcer`), which is there before its words and in
  reach while the page behind a list or dialog is not; no line on the page says
  it a second time, and a line that a page opens with is only read. A new key
  and the airports nearby that come while a list is open leave it open, with the
  focus. An answer that comes above what someone reads does not move it: on Add
  trip a refused place and the airports nearby, in Settings a test sent, a
  default saved and a summary sent. A link that opens a new tab shows an icon and
  says so to a screen reader, never in a tooltip: an official safety list in
  Settings, and a trip's booking links.
- `network.walk.ts`: a refresh of Trips and of Explore that fails, also
  offline; a sign out (also while Settings loads, and on an invite), a
  language change and a late delete that fail; an invite and a new trip whose
  answers get lost, both tried again; a save offline, given up with Cancel;
  a test message and a summary that take longer than the time limit.
- `first-page.walk.ts`: what `index.html` starts before the app's scripts run,
  which the walk holds: the reads and files of each page people open by its
  address, signed in and out, each read asked for once; someone else signing
  in in another tab meanwhile, or while the browser kept the page; a read
  that fails, is refused or is never answered; scripts that come after more
  than 25 seconds, and just before; two tabs whose early reads hang and take
  every connection (`line.ts`).
- `release.walk.ts`: a tab left open across a release: a page whose code is
  gone from the server, pointed at while a name is typed in Add trip, then
  opened with one full load; a page whose code stays missing, which shows the
  error page after one full load, and its Reload; a save on a slow line, which
  must arrive before the full load.

On Add trip, Edit trip, Explore and Settings the walk calls
`useEverything` (`hands.ts`). It types into every field in sight, ticks a
box in every group and opens every select, walks its options and closes it
with Escape, then puts each back as it was. A field that does not hold what
was typed fails the walk. The walk names the controls the
page must have, so it waits for them and fails without them; a control
added later to one of these pages is used without being named.

A walk fails on:

- an uncaught exception, a console error (anything the content security
  policy refuses is one), a text that could not be
  formatted (`message format failed`) or the app's error screen
  ("Something went wrong");
- a request to the app that is answered with a 4xx or 5xx status, or whose
  connection drops. The few refusals a walk is meant to get are its
  `expected`, such as the 404 of the trip that does not exist;
- a step that cannot be done, such as a button that is not there.

Not covered:

- a request that never answers, unless a step waits for what it brings;
- the setup page (only its redirect once there is an account) and a wrong
  password;
- a message really delivered: the walk makes up the answers to "Send a test"
  and "Send it now";
- a passkey in Firefox: Playwright has no device that answers there, so
  that walk goes as far as the browser's own prompt;
- pointing at, clicking or turning the globe. It is drawn on a stand-in map:
  answers for the map host come from `browser-check/map.ts`, not from the
  internet;
- the empty and most failed states: no trips, no price source, the 25
  seconds after which the app gives up on a server that does not answer;
- what a page looks like or says, beyond its heading. The
  [screenshots](#screenshots) are for that;
- Safari, and a real phone: the phone size is a small window with touch;
- a real Back to a page that the browser kept whole in memory (its
  back/forward cache): Playwright starts both browsers without it, and the
  headless shell that CI installs has none, so `kept.walk.ts` only sends the
  page the events of one (`pagehide`, `pageshow`). By hand, in a browser as
  people use it: open a trip, type another site's address in the same tab,
  have an admin remove the account from another browser, and go Back. The
  screen must stay blank, and the tab without the trip's name, until sign-in
  takes the trip's place, also on a slow line (the network tools of the
  browser can slow it down) and when the page is left and opened again before
  the answer. With the server stopped it must say so within 5 seconds and offer
  "Try again", and never show the trip. With the session still there, a half
  filled form must come back as it was once the server answers. A script can do
  it with the full Chromium (`channel: "chromium"`) and `ignoreDefaultArgs:
  ["--disable-back-forward-cache"]`, or with Playwright's Firefox and the
  preferences `browser.sessionhistory.max_total_viewers` 8 and
  `fission.bfcacheInParent` true. That the page was kept shows in the
  `pageshow` event: its `persisted` is true.

The walks type a few keys, pause, then type more, because that is when
lists change while they are open: whole values pasted at once (Playwright's
`fill`, as the screenshots do) miss that kind of bug. The whole job takes
about twelve minutes.

When a run fails, its page on GitHub lists each failed walk with its
browser and size, the step it stopped at and what it saw, with an error's
stack where the page logged one. The `browser-check` artifact has the Playwright report, a
trace and a picture of each failed walk, and the server log:

```sh
gh run download <run id> -n browser-check -D browser-check/report
cd browser-check && pnpm exec playwright show-report report
pnpm exec playwright show-trace report/data/<trace>.zip   # or trace.playwright.dev
```

To walk a branch, tag or commit by hand:

```sh
gh workflow run browser-check.yml -f ref=my-branch
```

The walks run against any server that has the demo data, best a freshly
seeded one: `FPT_URL` (default `http://localhost:8080`), `FPT_USERNAME` and
`FPT_PASSWORD` of the seeded account, then `pnpm install && pnpm exec
playwright install chromium firefox && pnpm walk` in `browser-check/`
(`pnpm walk explore` for one walk). The type check needs the API types,
which any `pnpm` command of [Checks](#checks) in `web/` writes. Without
`APPRISE_URL` on the server the notification choices do not show, and the
walks that use them fail: set it to an address where nothing listens, as
the workflow does. "Describe your trip" needs `DESCRIBE_API_KEY` (any value)
and `DESCRIBE_BASE_URL` at the fake model. Passkeys need `PUBLIC_URL` set to the address the walks
open, `http://localhost:8080`.

### Adding to the walks

A screen that changes gets its walk in the same pull request. A new field,
group of boxes or select on a page that calls `useEverything` is used
already; name it there, so the walk fails when it is missing. A button, a
dialog or a list goes into the walk that passes by it, pressed the way a
person would. Keep the walks few and broad; what they check is that nothing
breaks, not what the page shows.

A new page needs two things:

1. a line in `browser-check/pages.ts`: its path as the router has it, and
   the walk that opens it. Without it `web/src/app/router.test.ts` fails;
2. steps that open it, in that walk or in a new `<name>.walk.ts` (found by
   its name). Reach it by its link and wait for it with `arrive(page, path,
   heading)`, then call `useEverything`.

A walk that has to be signed out, or someone else, starts with
`test.use({ storageState: { cookies: [], origins: [] } })`, as
`sign-in.walk.ts` does. Walks run side by side on one account, so a walk
changes only what it made itself, or puts back what it changed. For an
account of its own, take `test` from `guests.ts`: `admin.guest(page)` signs
the page in as a new account, `admin.invite()` makes an invite, and what a
walk made is removed when it ends. Sign out with `pressSignOut` (`hands.ts`):
it waits until Settings has stopped moving.

## Screenshots

The web app is reviewed through pictures taken in CI, so nobody has to take
them by hand. The `screenshots` workflow runs only when started. It
builds the web app of a ref (`pnpm build`), serves it from a published
server image (`ghcr.io/jtylab-sh/flight-price-tracker:<tag>`, no Rust build),
creates the admin with the setup code from the server log, signs in, saves
one notification URL, blocks two airlines and takes every shot in
`screenshots/shots.ts`. The
server gets an `APPRISE_URL` where nothing listens, so Settings shows alerts
as on while no message leaves the runner, and `PUBLIC_URL` set to
`http://localhost:8080`, the address the browser uses, so passkeys are on
(localhost is a secure context). A run takes about 13 minutes.

```sh
gh workflow run screenshots.yml                         # the web app on main, image edge
gh workflow run screenshots.yml -f ref=my-branch        # the web app (and shot list) of a branch
gh workflow run screenshots.yml --ref my-branch -f ref=my-branch  # also the branch's workflow file
gh workflow run screenshots.yml -f image_tag=sha-1a2b3c # another server image
gh run list -w screenshots.yml -L 1                     # the run id
gh run download <run id> -n screenshots -D screenshots/out
```

The web app must fit the API of the server image: a branch that changes the
API needs its own image, which only `main` publishes today.

Every screen is taken in light and dark, English and Italian, on a desktop
(1280 by 800) and a phone (390 by 844), named
`<screen>.<theme>.<language>.<device>.png`, for example
`trips-empty.dark.it.phone.png`. Light, English, desktop also gets a
full-page picture, `<screen>.light.en.desktop.full.png`. Pictures are
taken at a fixed size and time zone, with reduced motion, from the top of
the page, once requests and the web font have finished loading and the globe has
drawn (Chromium draws WebGL in software there, with the real OpenFreeMap
tiles) or given up; the log names any picture where it gave up. The map
host is asked once per URL for the whole run: the capture keeps its
answers in memory and serves them to every picture (`mapFromMemory` in
`screenshots/globe.ts`), so a slow host costs one wait, not one per
picture, and an answer that failed is asked again next time. The run
still needs OpenFreeMap for that first fetch of each style, tile and
font: when it is down, the pictures show the globe's placeholder disc. The page's
clock stands still at the start of the run, and the trip's dates are a fixed
number of days after it, so only the dates shown change from run to run.

When something breaks, the run fails and uploads a `failure` artifact with
the server log and a Playwright trace of the browser context that failed;
open it with `pnpm exec playwright show-trace <file>` in `screenshots/`, or
at [trace.playwright.dev](https://trace.playwright.dev).

### Adding a screen

Add a line to `screenshots/shots.ts`, in the same pull request as the
screen:

```ts
{ name: "trip-new", path: "/trips/new", stage: "signed-in" },
```

`path` may carry a query, as `explore-nothing` does
(`/explore?price=1`). A fragment known only during the run, such as an
invite's token, comes from `hash`, as in `invite`.

`stage` says when it is taken: `first-run` (no account yet), `signed-out`,
`signed-in` (no trips yet), `with-trip` (after the capture adds the Madeira
trip, id 1, through the Add trip page, with filters: at most 1 stop, up to
8 hours each way, leaving on a Tuesday, Thursday or Friday, for 2
passengers), `all-types` (after it also adds, through the same page, the
one-way to Lisbon, id 2, the open jaw out to Lisbon and back from Porto,
id 3, and the open jaw out to Tokyo and back from Osaka, id 4, which finds
only its way out; all three are in `scripts/demo.ts`), `held` (the fake
Travelpayouts asks to wait an hour, so the server holds it for every later
search and check), then, once a second person, `guest`, has joined by
invite and signed in with a passkey (`screenshots/people.ts`), `invited`
(signed out, with one pending invite), `accounts` (as the admin) and
`guest` (as the second person). A shot can also `prepare` the page
before the picture, in the language of each variant, as `trip-new` does to
fill in the form, and `scrollTo` names a heading (in the variant's
language) to bring to the top of the picture, for a lower part of a page,
as `trip-sources` does; a form section's legend works too
(`trip-new-sources`). `block` lists URL patterns the page cannot reach,
for that shot only: `trips-offline` blocks the map host to show the Trips
page without its map.
Before each API keys picture the guest's keys are removed and two made again,
so every picture shows the same ones.

The capture takes pictures; what the app does is checked by the tests and
the [browser check](#browser-check). One thing is checked here, as the walks
have no real map: after the `with-trip` pictures the capture clicks the
globe's centre, and the run fails unless the trip opens.

The page must have an `h1`. The capture fails if the app redirects away
from `path`, if it shows its error screen, and on any error in the browser's
console, in a picture or between them (`screenshots/errors.ts`;
only the map host's are left out). A screen that is meant to cause one names
it in `expectedErrors`, as `invite-used` does. The `web` workflow typechecks the
script on pull requests; run the screenshot workflow on the branch to see
the pictures.

### Prices in the pictures

Prices come from `screenshots/fake-sources.ts`, stand-ins for the three
price sources that the job starts on the runner and points the server at
(`TRAVELPAYOUTS_BASE_URL`, `RYANAIR_BASE_URL` and `SERPAPI_BASE_URL`), with
a fake token and key: no real source is ever called. The same days always
get the same answers, in the shapes of the real ones:

- Travelpayouts: for round trips, the real sample of the server's tests
  (`server/tests/fixtures/travelpayouts/grouped_prices.json`) moved to the asked route and days. For one-way fares (`prices_for_dates`
  with `one_way=true`), the routes of the one-way and open-jaw trips as the
  real cache had them in December 2026: Bergamo to Lisbon from 26 EUR and
  Porto to Bergamo from 27 EUR (Ryanair), five days apart, the other Milan
  airports dearer, a few fares from Malpensa to Tokyo and none from Osaka.
  For Explore (`prices_for_dates`
  without a destination), three fares to each of 65 destinations from
  `screenshots/fixtures/explore-destinations.json` (the cheapest per destination of a
  real answer from Malpensa), on days, stays and prices that depend on the
  asked airport and month, a few destinations missing from each airport;
  from Fiumicino (FCO) it fails (500), for `explore-failing`, and from
  Ciampino (CIA) it asks to wait an hour (429 with `Retry-After`), for
  `explore-held`.
- Ryanair: Malpensa and Madeira both ways on Tuesdays and Thursdays, as in
  the real captures, no other route of the trip. One outbound day, about
  four weeks after the run, is cheaper than anything Travelpayouts has.
- SerpApi: two itineraries for the asked date pair, a direct Ryanair flight
  from Malpensa and a TAP connection from Linate, the cheapest of the trip
  on Ryanair's cheap day. Only the Google Flights engine is faked.

The server runs with all three sources on and
`SERPAPI_MONTHLY_SEARCHES=5`, so a day's share is one search (except in
the last four days of a month). Every source state in the pictures is the
server's own record of the first check: Ryanair and Travelpayouts are
asked first, SerpApi searches the cheapest pair they found and then stops
at today's share, so the trip shows three options from three sources and
Settings shows today's searches used up. The account blocks easyJet and
Wizz Air before the trip is added; with the trip's weekdays, some of
Travelpayouts' days are left out, which its line in Price sources counts
(`settings-airlines` then types "wizz" to show the matches). The job fails when a source did
not answer with prices. Once the first check is done, the capture runs
`screenshots/history.sql` on the server's database, for each trip it
added: the page's clock stands still while the server's runs on, so it
moves that check to the page's clock and adds four days of earlier checks
for the chart, priced a little above the first.

### README pictures

Pictures for the README are committed by hand, from a downloaded
`screenshots` artifact, to `docs/images/`, resized to keep them small (the
README's set stays under about 800 KB). Refresh them when a screen they show
changes.

## Releases

[release-please](https://github.com/googleapis/release-please) reads the
Conventional Commit titles on `main` and keeps a release pull request open.
It sets one version for the whole repository in `server/Cargo.toml`,
`server/Cargo.lock`, `web/package.json` and `docs/openapi.json`, and writes
`CHANGELOG.md`. The first release is `0.1.0`.

Merging the release pull request tags `vX.Y.Z`, creates the GitHub release
with `compose.yaml` and the env file (as `env.example`) attached, and builds the image from the
tag as `X.Y.Z`, `X.Y`, `X` (from 1.0 on) and `latest`.

The release pull request is opened with the default `GITHUB_TOKEN`, and pull
requests made that way start no workflows, so it gets no CI by itself. Close
and reopen it to run the checks; no extra token is needed.

A change that touches only configuration does not refresh an open release
pull request. Edit its description by hand, then run the `release` workflow
again: it has no manual trigger, so re-run its latest run on `main`
(`gh run rerun <run id>`).

## Dependency updates

Dependabot opens grouped pull requests once a week: one for Rust crates, one
each for the npm packages of `web/`, `screenshots/` and `browser-check/`,
and one for GitHub Actions and the Dockerfile's base images.
The `node` and `cargo-chef` images get digest updates only, because their
versions are also pinned in `web/.node-version` and
`server/rust-toolchain.toml`: bump each pair together, by hand.

## The public repository

Done:

- The repository is public.
- Private vulnerability reporting is on; `SECURITY.md` points to it.

Still open:

- Third-party license notices inside the image: cargo-about for the server,
  the bundler's license output for the web app. The image on `ghcr.io` stays
  private until they are in; until then people build it themselves
  ([Quick start](../README.md#quick-start)).
- Branch protection on `main` with the CI checks required.
- arm64 on every image build.

Earlier pull requests are not public. Commit titles up to `3b9910b` still end
with their numbers, such as `(#48)`: those are not the pull requests or issues
that have the same number here. `3b9910b` itself ends in `(#49)` and is not
in a release yet: if the next release pull request links that number in
`CHANGELOG.md`, remove the number and its link before merging.
