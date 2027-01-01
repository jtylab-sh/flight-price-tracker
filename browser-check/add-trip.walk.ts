import type { Page } from "@playwright/test";
import {
  arrive,
  arrowAround,
  choose,
  comeBack,
  escapeList,
  inPage,
  typeSlowly,
  useEverything,
} from "./hands.ts";
import { en, expect, test } from "./watch.ts";

const form = en.tripForm;
const trip = en.trip;

async function airportField(page: Page, label: string) {
  await page.getByRole("combobox", { name: label, exact: true }).click();
}

/** The UTC day `days` from now as the date field of en-US takes it, MMDDYYYY. */
function day(days: number) {
  const [year, month, date] = new Date(Date.now() + days * 86_400_000)
    .toISOString()
    .slice(0, 10)
    .split("-");
  return `${month}${date}${year}`;
}

/** From: airports picked by mouse and keyboard, typed again after each. */
async function leaveFrom(page: Page) {
  await airportField(page, form.origins);
  await typeSlowly(page, "mi");
  await page.getByRole("option").first().waitFor();
  await typeSlowly(page, "lan");
  await arrowAround(page);
  await page.getByRole("option", { name: /^LIN / }).click();
  await typeSlowly(page, "be");
  await typeSlowly(page, "rg");
  await page.getByRole("option", { name: /^BGY / }).click();
  await typeSlowly(page, "lo");
  await typeSlowly(page, "ndon");
  await escapeList(page);
  await page.getByRole("button", { name: /^Remove BGY/ }).click();
  await airportField(page, form.origins);
  await typeSlowly(page, "mx");
  await typeSlowly(page, "p");
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("Enter");
}

/** "Use my location", refused by the browser, then allowed near Milan. */
async function useLocation(page: Page) {
  const text = en.airports;
  const button = page.getByRole("button", { name: text.useLocation });
  const context = page.context();
  // Allows nothing: without this Firefox asks, and nobody is there to answer.
  await context.grantPermissions([]);
  await button.click();
  await inPage(page, text.location.denied).waitFor();
  await context.setGeolocation({ latitude: 45.46, longitude: 9.19 });
  await context.grantPermissions(["geolocation"]);
  await button.click();
  const nearby = page.getByRole("group", { name: text.nearbyTitle });
  await nearby.locator("label").last().click();
  await page.getByRole("button", { name: /^Add \d+ airports?$/ }).click();
  await nearby.waitFor({ state: "hidden" });
}

/** The days typed, then others picked on the calendar. */
async function pickDays(page: Page) {
  const window = page.getByRole("group", { name: form.window, exact: true });
  const parts = window.getByRole("spinbutton");
  await parts.first().click();
  // A day that does not exist is corrected, and its year stays as typed.
  const year = day(365).slice(-4);
  await typeSlowly(page, `0230${year}`);
  await expect(parts.nth(2)).toHaveText(year);
  await parts.first().click();
  await typeSlowly(page, day(21) + day(63));
  await window.getByRole("button", { name: form.openCalendar }).click();
  const calendar = page.getByRole("dialog");
  await calendar.getByRole("button", { name: form.nextMonth }).click();
  // The grid also shows the last days of the month before: a 24 of its own in
  // some months.
  const month = calendar.locator("[role=button]:not([data-outside-month])");
  await month.filter({ hasText: /^10$/ }).click();
  await month.filter({ hasText: /^24$/ }).click();
  await calendar.waitFor({ state: "hidden" });
}

/** What a trip's own page offers, up to deleting it. */
async function useTripPage(page: Page) {
  const press = (name: string) =>
    page.getByRole("button", { name, exact: true }).click();
  const asked = page.waitForResponse((answer) =>
    answer.url().endsWith("/check"),
  );
  await press(trip.checkNow);
  await asked;
  await press(trip.pause);
  await press(trip.resume);
  await page.getByRole("button", { name: trip.pause, exact: true }).waitFor();
  const dialog = page.getByRole("alertdialog", { name: trip.deleteTitle });
  await press(trip.delete);
  await dialog.getByRole("button", { name: trip.cancel }).click();
  await dialog.waitFor({ state: "hidden" });
  await press(trip.delete);
  await dialog.getByRole("button", { name: trip.deleteConfirm }).click();
  await arrive(page, "/trips", en.trips.title);
}

// Refused a moment after the trip's first check, and the page says so.
test.use({ expected: [/^429 POST \/api\/trips\/\d+\/check$/] });

test("add a trip, typed key by key, use its page, delete it", async ({
  page,
}) => {
  // The last answer to arrive: the form has to wait for it, or it starts
  // without its Notifications group, which `useEverything` looks for.
  await page.route(
    "**/api/me/notifications",
    async (route) => {
      await page.waitForTimeout(1000);
      await route.continue();
    },
    { times: 1 },
  );
  await page.goto("/trips/new");
  await arrive(page, "/trips/new", form.addTitle);
  await leaveFrom(page);
  await useLocation(page);

  await airportField(page, form.destinations);
  await typeSlowly(page, "fu");
  await typeSlowly(page, "nch");
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("Enter");

  // The other kinds of trip, one with a list closed over them, then back.
  const kind = (name: string) => page.locator("label", { hasText: name });
  await kind(form.types.open_jaw).click();
  await airportField(page, form.returnOrigins);
  await typeSlowly(page, "po");
  await typeSlowly(page, "r");
  // Picks nothing, so the text and its list stay for Escape to close.
  await page.keyboard.press("Enter");
  await escapeList(page);
  await kind(form.types.one_way).click();
  await kind(form.types.round_trip).click();

  await pickDays(page);
  for (const [label, days] of [
    [form.minDays, "5"],
    [form.maxDays, "7"],
  ] as const) {
    await page.getByLabel(label, { exact: true }).fill("");
    await typeSlowly(page, days);
  }
  await page.locator("summary", { hasText: en.filters.title }).click();
  await choose(page, form.sources, form.sourcesChosen);
  await useEverything(page, {
    fields: [
      en.describeTrip.label,
      form.origins,
      form.destinations,
      form.minDays,
      form.maxDays,
      en.filters.travel,
      en.filters.passengers,
      form.name,
    ],
    boxes: [
      en.filters.leaveOn,
      en.filters.backOn,
      form.sourcesPick,
      form.notify,
    ],
    selects: [en.filters.stops, form.interval, form.sources],
  });
  await choose(page, en.filters.stops, 2);
  await choose(page, form.interval, 2);

  const name = `Walk ${Date.now()}`;
  await page.getByLabel(form.name, { exact: true }).click();
  await typeSlowly(page, name);
  await page.getByRole("button", { name: form.save }).click();
  await arrive(page, /^\/trips\/\d+$/, name);
  await useTripPage(page);
});

test.describe("the notification defaults cannot be read", () => {
  test.use({ expected: [/^403 GET \/api\/me\/notifications$/] });

  test("the form opens, and keeps what is typed", async ({ page }) => {
    const defaults = "**/api/me/notifications";
    await page.route(defaults, (route) => route.fulfill({ status: 403 }));
    await page.goto("/trips/new");
    await arrive(page, "/trips/new", form.addTitle);
    const name = page.getByLabel(form.name, { exact: true });
    await name.click();
    await typeSlowly(page, "Aut");
    const again = page.waitForResponse(defaults);
    await comeBack(page);
    await again;
    await typeSlowly(page, "umn");
    await expect(name).toHaveValue("Autumn");
  });
});

test.describe("the airport list does not load", () => {
  test.use({ expected: [/\/assets\/airports|dynamically imported module/] });

  test("the field keeps the focus while it is tried again", async ({
    page,
  }) => {
    // The list itself, not the small files of code with the same name.
    await page.route(/\/assets\/airports-.*\.js$/, async (route) => {
      const response = await route.fetch();
      const { length } = await response.body();
      await (length > 100_000 ? route.abort() : route.fulfill({ response }));
    });
    await page.goto("/trips/new");
    await arrive(page, "/trips/new", form.addTitle);
    const retry = page.getByRole("button", { name: en.airports.retry });
    await retry.first().click();
    await expect(
      page.getByRole("combobox", { name: form.origins, exact: true }),
    ).toBeFocused();
    // The page keeps asking: an answer may still be on its way.
    await page.unrouteAll({ behavior: "wait" });
  });
});
