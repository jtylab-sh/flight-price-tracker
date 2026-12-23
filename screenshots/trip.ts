import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { setTimeout } from "node:timers/promises";
import type { Page } from "playwright";
import en from "../web/src/app/i18n/messages/en.json" with { type: "json" };
import it from "../web/src/app/i18n/messages/it.json" with { type: "json" };
import type { Language } from "../web/src/app/i18n/language.ts";
import type { components } from "../web/src/api/schema.d.ts";
import { LISBON, LISBON_PORTO, MADEIRA, TOKYO_OSAKA } from "../scripts/demo.ts";

type NewTrip = components["schemas"]["NewTrip"];

export const CATALOGS = { en, it } satisfies Record<Language, typeof en>;

/** The digits of a YYYY-MM-DD day in the order the date field of `language` takes them. */
function typed(language: Language, date: string) {
  const [year, month, day] = date.split("-");
  return language === "en" ? `${month}${day}${year}` : `${day}${month}${year}`;
}

async function pickAirport(page: Page, field: string, code: string) {
  await page.getByRole("combobox", { name: field, exact: true }).fill(code);
  await page.getByRole("option", { name: new RegExp(`^${code} `) }).click();
}

/**
 * Fills the Add trip form with a demo trip, the Madeira trip unless told
 * otherwise, without saving it: its type, airports, window, stay and name.
 */
export async function fillTrip(
  page: Page,
  language: Language,
  trip: NewTrip = MADEIRA,
) {
  const text = CATALOGS[language].tripForm;
  const type = trip.tripType ?? "round_trip";
  if (type !== "round_trip") {
    await page.locator("label", { hasText: text.types[type] }).click();
    const radio = page.getByRole("radio", { name: text.types[type] });
    if (!(await radio.isChecked())) throw new Error(`${type} is not chosen`);
  }
  const airports = [
    [text.origins, trip.origins],
    [text.destinations, trip.destinations],
    [text.returnOrigins, trip.returnOrigins ?? []],
  ] as const;
  for (const [field, codes] of airports) {
    for (const code of codes) await pickAirport(page, field, code);
  }
  await page
    .getByRole("group", { name: text.window, exact: true })
    .getByRole("spinbutton")
    .first()
    .click();
  await page.keyboard.type(
    typed(language, trip.earliestDeparture) +
      typed(language, trip.latestReturn),
  );
  const { minStayDays, maxStayDays, name } = trip;
  if (minStayDays != null && maxStayDays != null) {
    await page.getByLabel(text.minDays, { exact: true }).fill(`${minStayDays}`);
    await page.getByLabel(text.maxDays, { exact: true }).fill(`${maxStayDays}`);
  }
  await page.getByLabel(text.name, { exact: true }).fill(name ?? "");
  // Leave the last field, so its value is committed and nothing has focus.
  await page.getByRole("heading", { level: 1 }).click();
}

/**
 * Fills the form, then opens "Price sources" on "Only the ones I pick" and
 * leaves SerpApi out, as someone keeping the paid searches for other trips.
 */
export async function pickSources(page: Page, language: Language) {
  await fillTrip(page, language);
  const text = CATALOGS[language];
  await page
    .getByRole("button", { name: text.tripForm.sourcesDefault })
    .click();
  await page
    .getByRole("option", { name: text.tripForm.sourcesChosen, exact: true })
    .click();
  await page.locator("label", { hasText: text.sources.names.serpapi }).click();
  await page.getByRole("heading", { level: 1 }).click();
}

const WEEKDAYS = [
  "monday",
  "tuesday",
  "wednesday",
  "thursday",
  "friday",
  "saturday",
  "sunday",
];

/** A weekday's short name in `language`, as the form's boxes show it. */
function weekday(language: Language, name: string) {
  // 1 January 2024 was a Monday.
  const day = new Date(Date.UTC(2024, 0, 1 + WEEKDAYS.indexOf(name)));
  return new Intl.DateTimeFormat(language, {
    weekday: "short",
    timeZone: "UTC",
  }).format(day);
}

/**
 * Fills the form, then opens Filters: at most 1 stop, up to 8 hours each
 * way, leaving on a Tuesday, Thursday or Friday, for 2 passengers. Every
 * source still has prices that pass: Ryanair flies on Tuesdays and
 * Thursdays, and the TAP connection has one stop.
 */
export async function setFilters(page: Page, language: Language) {
  await fillTrip(page, language);
  const text = CATALOGS[language].filters;
  const { maxStops, maxTravelMinutes, departureWeekdays, passengers } = MADEIRA;
  await page.locator("summary", { hasText: text.title }).click();
  await page.getByRole("button", { name: text.anyStops }).click();
  // Any, direct only, then up to 1 and 2 stops.
  await page
    .getByRole("option")
    .nth(maxStops + 1)
    .click();
  await page
    .getByLabel(text.travel, { exact: true })
    .fill(`${maxTravelMinutes / 60}`);
  const leave = page.getByRole("group", { name: text.leaveOn, exact: true });
  for (const day of departureWeekdays) {
    await leave.locator("label", { hasText: weekday(language, day) }).click();
  }
  await page.getByLabel(text.passengers, { exact: true }).fill(`${passengers}`);
  await page.getByRole("heading", { level: 1 }).click();
}

/**
 * Adds a demo trip through the page, the Madeira trip with its filters
 * unless told otherwise, and returns the id it got (1 for the first trip
 * on a fresh server).
 */
export async function addTrip(page: Page, trip?: NewTrip) {
  await page.goto("/trips/new");
  if (trip) await fillTrip(page, "en", trip);
  else await setFilters(page, "en");
  await page.getByRole("button", { name: en.tripForm.save }).click();
  await page.waitForURL(/\/trips\/\d+$/);
  return Number(new URL(page.url()).pathname.split("/").at(-1));
}

type SavedTrip = components["schemas"]["Trip"];

/**
 * Waits until the first check of trip `id` is done; with `priced`, until it
 * has found prices.
 */
export async function waitForCheck(page: Page, id: number, priced = true) {
  for (let second = 0; second < 90; second++) {
    const response = await page.request.get(`/api/trips/${id}`);
    const { trip } = (await response.json()) as { trip: SavedTrip };
    if (trip.lastError) {
      throw new Error(`The first check of trip ${id} failed: ${trip.lastError}`);
    }
    if (priced ? trip.best : trip.lastCheckedAt) return;
    await setTimeout(1000);
  }
  throw new Error(`Trip ${id}: no ${priced ? "prices" : "check"} in 90 seconds`);
}

/**
 * Adds the trips of the `all-types` shots through Add trip and waits for
 * their first checks: the one-way (id 2), the open jaw (3) and the open jaw
 * that finds only its way out (4). Returns their ids.
 */
export async function addTripTypes(page: Page) {
  const oneWay = await addTrip(page, LISBON);
  const openJaw = await addTrip(page, LISBON_PORTO);
  const outOnly = await addTrip(page, TOKYO_OSAKA);
  await waitForCheck(page, oneWay);
  await waitForCheck(page, openJaw);
  await waitForCheck(page, outOnly, false);
  return [oneWay, openJaw, outOnly];
}

/**
 * Moves the first check of trip `id` to the page's clock `now` and adds
 * earlier checks (history.sql). The database is in DATABASE_FILE, owned by
 * the container's user, hence sudo.
 */
export function backdateChecks(now: Date, id: number) {
  const database = process.env.DATABASE_FILE;
  if (!database) throw new Error("DATABASE_FILE is not set");
  const seconds = String(now.getTime() / 1000);
  const set = (name: string, value: string) => [
    "-cmd",
    `.parameter set ${name} ${value}`,
  ];
  execFileSync(
    "sudo",
    [
      "sqlite3",
      "-bail",
      ...set("@now", seconds),
      ...set("@trip", String(id)),
      database,
    ],
    {
      input: readFileSync(new URL("history.sql", import.meta.url)),
      stdio: ["pipe", "inherit", "inherit"],
    },
  );
}
