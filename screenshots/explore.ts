// What the Explore shots do, and the check that Explore turns a
// destination into a trip (the roadmap's "done when" of v0.4).
import type { Page } from "playwright";
import type { Language } from "../web/src/app/i18n/language.ts";
import { MADEIRA } from "../scripts/demo.ts";
import { CATALOGS } from "./trip.ts";

const firstRow = (page: Page) => page.locator('li[id^="destination-"]').first();

/** Chooses the cheapest destination, which shows its fare and the button. */
export async function chooseDestination(page: Page, language: Language) {
  await firstRow(page).getByRole("button").click();
  await page
    .getByRole("link", { name: CATALOGS[language].explore.track })
    .waitFor();
  // The pointer would light up the row it ends on.
  await page.mouse.move(0, 0);
}

/** The trip Explore should make of `code`, as GET /api/trips/{id} has it. */
function expectedTrip(code: string) {
  // Explore's defaults: next month (UTC), 5 to 7 days; direct asked for.
  const now = new Date();
  const day = (date: Date) => date.toISOString().slice(0, 10);
  const year = now.getUTCFullYear();
  const month = now.getUTCMonth() + 1;
  const lastDay = new Date(Date.UTC(year, month + 1, 0));
  return {
    origins: [...MADEIRA.origins],
    destinations: [code],
    earliestDeparture: day(new Date(Date.UTC(year, month, 1))),
    latestReturn: day(new Date(lastDay.getTime() + 7 * 86_400_000)),
    minStayDays: 5,
    maxStayDays: 7,
    maxStops: 0,
  };
}

/**
 * Opens Explore with its defaults (the Madeira trip's airports, next
 * month, 5 to 7 days) and direct only, chooses the cheapest destination,
 * checks that its button opens Add trip filled in with it, saves, and
 * checks every value Explore fills in on the new trip.
 */
export async function exploreToTrip(page: Page) {
  const text = CATALOGS.en;
  await page.goto("/explore?direct=1");
  const code = (await firstRow(page).getAttribute("id"))?.slice(12);
  if (!code) throw new Error("Explore shows no destination");
  await chooseDestination(page, "en");
  await page.getByRole("link", { name: text.explore.track }).click();
  await page.waitForURL("**/trips/new");
  for (const [field, codes] of [
    [text.tripForm.origins, MADEIRA.origins],
    [text.tripForm.destinations, [code]],
  ] as const) {
    const chips = page.getByRole("list", {
      name: text.airports.selected.replace("{field}", field),
    });
    for (const each of codes) await chips.getByText(each).first().waitFor();
  }
  await page.getByRole("button", { name: text.tripForm.save }).click();
  await page.waitForURL(/\/trips\/\d+$/);
  const id = new URL(page.url()).pathname.split("/").at(-1) ?? "";
  const response = await page.request.get(`/api/trips/${id}`);
  const { trip } = (await response.json()) as {
    trip: Record<string, unknown>;
  };
  const expected = expectedTrip(code);
  const saved = Object.fromEntries(
    Object.keys(expected).map((key) => [key, trip[key]]),
  );
  if (JSON.stringify(saved) !== JSON.stringify(expected))
    throw new Error(
      `Explore saved ${JSON.stringify(saved)}, expected ${JSON.stringify(expected)}`,
    );
  console.log(
    `explore turned ${code} into trip ${id}: ${JSON.stringify(saved)}`,
  );
}
