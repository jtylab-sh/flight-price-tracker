import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { setTimeout } from "node:timers/promises";
import type { Page } from "playwright";
import en from "../web/src/app/i18n/messages/en.json" with { type: "json" };
import it from "../web/src/app/i18n/messages/it.json" with { type: "json" };
import type { Language } from "../web/src/app/i18n/language.ts";

export const CATALOGS = { en, it } satisfies Record<Language, typeof en>;

/**
 * What the page's clock says for the whole run: when it started. The server
 * runs on the real clock, so everything is dated from the day of the run.
 */
export const NOW = new Date();

/** The UTC day `days` after the run started, as year, month and day. */
function ahead(days: number) {
  const date = new Date(NOW.getTime() + days * 86_400_000);
  return [date.getUTCFullYear(), date.getUTCMonth() + 1, date.getUTCDate()];
}

// The Madeira trip's window: six weeks, starting three weeks after the run.
const WINDOW = { start: ahead(21), end: ahead(63) };

/** The digits of a day in the order the date field of `language` takes them. */
function typed(language: Language, [year, month, day]: readonly number[]) {
  const pad = (n = 0) => String(n).padStart(2, "0");
  return language === "en"
    ? `${pad(month)}${pad(day)}${String(year)}`
    : `${pad(day)}${pad(month)}${String(year)}`;
}

async function pickAirport(page: Page, field: string, code: string) {
  await page.getByRole("combobox", { name: field, exact: true }).fill(code);
  await page.getByRole("option", { name: new RegExp(`^${code} `) }).click();
}

/** Fills the Add trip form with the Madeira trip, without saving it. */
export async function fillTrip(page: Page, language: Language) {
  const text = CATALOGS[language].tripForm;
  await pickAirport(page, text.origins, "MXP");
  await pickAirport(page, text.origins, "LIN");
  await pickAirport(page, text.origins, "BGY");
  await pickAirport(page, text.destinations, "FNC");
  await page
    .getByRole("group", { name: text.window, exact: true })
    .getByRole("spinbutton")
    .first()
    .click();
  await page.keyboard.type(
    typed(language, WINDOW.start) + typed(language, WINDOW.end),
  );
  await page.getByLabel(text.minDays, { exact: true }).fill("5");
  await page.getByLabel(text.maxDays, { exact: true }).fill("7");
  await page.getByLabel(text.name, { exact: true }).fill("Madeira");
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

/** A weekday's short name in `language`, as the form's boxes show it; Monday is 0. */
function weekday(language: Language, index: number) {
  const day = new Date(Date.UTC(2024, 0, 1 + index));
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
  await page.locator("summary", { hasText: text.title }).click();
  await page.getByRole("button", { name: text.anyStops }).click();
  // Any, direct only, then up to 1 stop.
  await page.getByRole("option").nth(2).click();
  await page.getByLabel(text.travel, { exact: true }).fill("8");
  const leave = page.getByRole("group", { name: text.leaveOn, exact: true });
  for (const day of [1, 3, 4]) {
    await leave.locator("label", { hasText: weekday(language, day) }).click();
  }
  await page.getByLabel(text.passengers, { exact: true }).fill("2");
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
