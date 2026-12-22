import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { setTimeout } from "node:timers/promises";
import type { Page } from "playwright";
import en from "../web/src/app/i18n/messages/en.json" with { type: "json" };
import it from "../web/src/app/i18n/messages/it.json" with { type: "json" };
import type { Language } from "../web/src/app/i18n/language.ts";
import { MADEIRA } from "../scripts/demo.ts";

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

/** Fills the Add trip form with the Madeira trip, without saving it. */
export async function fillTrip(page: Page, language: Language) {
  const text = CATALOGS[language].tripForm;
  for (const code of MADEIRA.origins) {
    await pickAirport(page, text.origins, code);
  }
  for (const code of MADEIRA.destinations) {
    await pickAirport(page, text.destinations, code);
  }
  await page
    .getByRole("group", { name: text.window, exact: true })
    .getByRole("spinbutton")
    .first()
    .click();
  await page.keyboard.type(
    typed(language, MADEIRA.earliestDeparture) +
      typed(language, MADEIRA.latestReturn),
  );
  const { minStayDays, maxStayDays, name } = MADEIRA;
  await page.getByLabel(text.minDays, { exact: true }).fill(`${minStayDays}`);
  await page.getByLabel(text.maxDays, { exact: true }).fill(`${maxStayDays}`);
  await page.getByLabel(text.name, { exact: true }).fill(name);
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
  await page
    .locator("label", { hasText: text.sources.names.serpapi })
    .click();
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
 * Adds the Madeira trip, with its filters, through the page; it gets id 1
 * on a fresh server.
 */
export async function addTrip(page: Page) {
  await page.goto("/trips/new");
  await setFilters(page, "en");
  await page.getByRole("button", { name: en.tripForm.save }).click();
  await page.waitForURL("**/trips/1");
}

/** Waits until the first check of the Madeira trip has found prices. */
export async function waitForPrices(page: Page) {
  for (let second = 0; second < 90; second++) {
    const response = await page.request.get("/api/trips/1");
    const { trip } = (await response.json()) as {
      trip: { best: unknown; lastError: unknown };
    };
    if (trip.best) return;
    if (trip.lastError) {
      throw new Error(`The first check failed: ${String(trip.lastError)}`);
    }
    await setTimeout(1000);
  }
  throw new Error("No prices 90 seconds after adding the trip");
}

/**
 * Moves the trip's first check to the page's clock `now` and adds earlier
 * checks (history.sql). The database is in DATABASE_FILE, owned by the
 * container's user, hence sudo.
 */
export function backdateChecks(now: Date) {
  const database = process.env.DATABASE_FILE;
  if (!database) throw new Error("DATABASE_FILE is not set");
  const seconds = String(now.getTime() / 1000);
  execFileSync(
    "sudo",
    ["sqlite3", "-bail", "-cmd", `.parameter set @now ${seconds}`, database],
    {
      input: readFileSync(new URL("history.sql", import.meta.url)),
      stdio: ["pipe", "inherit", "inherit"],
    },
  );
}
