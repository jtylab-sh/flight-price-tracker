// "Describe your trip" on Add trip. The model is the fake's
// (`screenshots/fake-model.ts`): it knows three texts and works their dates
// out from the day the server told it.
import type { Page } from "@playwright/test";
import { EXAMPLE, FAILS, UNCLEAR } from "../screenshots/fake-model.ts";
import { signIn, SIGNED_OUT, test } from "./guests.ts";
import {
  announced,
  arrive,
  comeBack,
  hold,
  inPage,
  navigate,
  SPEAKER,
  typeSlowly,
} from "./hands.ts";
import { answer, button, read } from "./saves.ts";
import { en, expect } from "./watch.ts";

const { describeTrip, filters } = en;
const form = en.tripForm;
const READ = "/api/describe-trip";
const TRIPS = "/api/trips";

test.use({ storageState: SIGNED_OUT });

const box = (page: Page) =>
  page.getByLabel(describeTrip.label, { exact: true });
const nameOf = (page: Page) => page.getByLabel(form.name, { exact: true });
const fill = (page: Page) => button(page, describeTrip.fill);
const chip = (page: Page, code: string) =>
  page.getByRole("button", { name: new RegExp(`^Remove ${code} `) });

/** Opens Add trip, and counts the calls to the model from then on. */
async function open(page: Page) {
  const calls = { sent: 0 };
  page.on("request", (request) => {
    if (request.url().endsWith(READ)) calls.sent += 1;
  });
  await page.goto("/trips/new");
  await arrive(page, "/trips/new", form.addTitle);
  await box(page).waitFor();
  return calls;
}

/** Has `text` read, and waits for what the box says of it. */
async function describe(page: Page, text: string, outcome: string | RegExp) {
  await box(page).fill(text);
  await announced(page, () => fill(page).click(), outcome);
}

test("a trip typed in one's own words fills the form", async ({
  page,
  admin,
}) => {
  await admin.guest(page);
  const calls = await open(page);
  await fill(page).click();
  await expect(box(page)).toBeFocused();
  await page.getByText(form.problems.required, { exact: true }).waitFor();
  await typeSlowly(page, EXAMPLE);
  expect(calls.sent, "nothing sent before the button").toBe(0);
  const reading = await hold(page, `**${READ}`);
  await announced(page, () => fill(page).click(), describeTrip.reading);
  // Pressed again while it reads: still one call.
  await fill(page).click({ force: true });
  await announced(page, async () => reading.release(), describeTrip.done);
  await chip(page, "FNC").waitFor();
  await expect(page.getByLabel(form.minDays, { exact: true })).toHaveValue(
    "5 days",
  );
  // The filters are open, since the text has some.
  await expect(page.getByLabel(filters.travel, { exact: true })).toHaveValue(
    "8 hours",
  );
  await expect(page.locator("main [aria-invalid=true]")).toHaveCount(0);

  await button(page, form.save).click();
  await page.waitForURL(/\/trips\/\d+$/);
  expect(calls.sent).toBe(1);
  expect(await read<object[]>(page, TRIPS)).toMatchObject([
    {
      tripType: "round_trip",
      origins: ["BGY", "LIN", "MXP"],
      destinations: ["FNC"],
      earliestDeparture: expect.stringMatching(/-01-12$/),
      latestReturn: expect.stringMatching(/-02-23$/),
      minStayDays: 5,
      maxStayDays: 7,
      departureWeekdays: ["tuesday", "thursday", "friday"],
      returnWeekdays: [],
      maxStops: null,
      maxTravelMinutes: 480,
      passengers: 2,
    },
  ]);
});

test("what a text leaves out shows at once, and goes with the next text", async ({
  page,
  admin,
}) => {
  await admin.guest(page);
  await open(page);
  const { required, requiredAirport } = form.problems;
  const missing = page.getByText(required, { exact: true });
  const shortest = page.getByLabel(form.minDays, { exact: true });
  const places = describeTrip.places.replace("{places}", "Atlantis");

  await describe(page, UNCLEAR, places);
  await expect(fill(page)).toBeFocused();
  await chip(page, "MXP").waitFor();
  // The shortest and the longest stay, and where to.
  await expect(missing).toHaveCount(2);
  await page.getByText(requiredAirport, { exact: true }).waitFor();

  // Typed while the next text is read: gone with the form it was typed in.
  const reading = await hold(page, `**${READ}`);
  await box(page).fill(EXAMPLE);
  await fill(page).click();
  await reading.asked;
  await nameOf(page).click();
  await typeSlowly(page, "Atlantis");
  reading.release();
  await expect(nameOf(page)).toHaveValue("");
  await expect(page.locator("main")).toBeFocused();
  await expect(shortest).toHaveValue("5 days");
  await expect(missing).toHaveCount(0);
  await expect(page.getByText(places)).toHaveCount(0);

  await describe(page, UNCLEAR, places);
  await expect(shortest).toHaveValue("");
  await expect(page.getByLabel(filters.travel, { exact: true })).toBeHidden();
  await expect(chip(page, "FNC")).toHaveCount(0);
});

test.describe("a text that is not read", () => {
  test.use({ expected: [/^(503|429|no answer) POST \/api\/describe-trip/] });

  test("leaves the form and the text as they are", async ({ page, admin }) => {
    await admin.guest(page);
    const calls = await open(page);
    const failed = page.getByText(describeTrip.failed, { exact: true });
    const isKept = async (text: string) => {
      await expect(box(page)).toHaveValue(text);
      await expect(nameOf(page)).toHaveValue("Autumn");
      await expect(fill(page)).toBeFocused();
    };
    await nameOf(page).click();
    await typeSlowly(page, "Autumn");

    await box(page).fill(FAILS);
    await fill(page).click();
    await failed.waitFor();
    // Long enough for a second try, if there were one.
    await page.waitForTimeout(2_000);
    expect(calls.sent).toBe(1);
    await isKept(FAILS);

    await describe(page, "Good morning", describeTrip.nothing);
    await expect(failed).toHaveCount(0);
    await isKept("Good morning");

    // One message at a time: a text not sent takes away what was said.
    const nothing = page.getByText(describeTrip.nothing, { exact: true });
    await box(page).fill("a".repeat(501));
    await page
      .getByText(form.problems.too_long.replace("{max}", "500"))
      .waitFor();
    await expect(nothing).toHaveCount(0);
    await box(page).fill("");
    await fill(page).click();
    await page.getByText(form.problems.required, { exact: true }).waitFor();
    await box(page).fill("Good");
    await expect(nothing).toHaveCount(0);

    await page.route(
      `**${READ}`,
      (route) =>
        route.fulfill({
          status: 429,
          headers: { "Retry-After": "7200" },
          json: { status: 429, detail: "by the walk", code: "readings_used" },
        }),
      { times: 1 },
    );
    await box(page).fill(EXAMPLE);
    await fill(page).click();
    const limit = describeTrip.limit.replace("{time}", "in 2 hours");
    await page.getByText(limit, { exact: true }).waitFor();
    await isKept(EXAMPLE);

    // Offline it says so at once, and sends nothing later by itself.
    await page.context().setOffline(true);
    await fill(page).click();
    await page
      .getByText(`${describeTrip.failed} ${en.errors.offline}`)
      .waitFor();
    const { sent } = calls;
    await page.context().setOffline(false);
    await page.waitForTimeout(1_000);
    expect(calls.sent).toBe(sent);
    await isKept(EXAMPLE);

    await announced(page, () => fill(page).click(), describeTrip.done);
    await expect(nameOf(page)).toHaveValue("");
  });
});

const refuseSaves = (page: Page) =>
  page.route(`**${TRIPS}`, (route) =>
    route.request().method() === "POST"
      ? route.fulfill({
          status: 422,
          json: {
            status: 422,
            detail: "refused by the walk",
            errors: [{ field: "name", code: "control_characters" }],
          },
        })
      : route.fallback(),
  );

test.describe("a save the server refuses", () => {
  test.use({ expected: [/^422 POST \/api\/trips$/] });

  test("a button pressed twice sends one text", async ({ page, admin }) => {
    await admin.guest(page);
    const calls = await open(page);
    await refuseSaves(page);
    await describe(page, EXAMPLE, describeTrip.done);
    const reading = await hold(page, `**${READ}`);
    await fill(page).dblclick();
    await reading.asked;
    await page.waitForTimeout(500);
    expect(calls.sent).toBe(2);

    // The save drops that text, still being read: the button works again.
    await button(page, form.save).click();
    await page.getByText(form.problems.control_characters).waitFor();
    await fill(page).focus();
    for (let held = 0; held < 3; held++) await page.keyboard.down("Enter");
    await page.keyboard.up("Enter");
    await fill(page).click({ force: true });
    await page.waitForTimeout(500);
    expect(calls.sent).toBe(3);
    await announced(page, async () => reading.release(), describeTrip.done);
    expect(calls.sent).toBe(3);
  });

  test("a text read before, during or after it", async ({ page, admin }) => {
    await admin.guest(page);
    await open(page);
    const refusal = page.getByText(form.problems.control_characters);
    await refuseSaves(page);
    await describe(page, EXAMPLE, describeTrip.done);
    await button(page, form.save).click();
    await refusal.waitFor();
    await expect(nameOf(page)).toBeFocused();

    // The new form has nothing of the old one's refusal.
    await describe(page, EXAMPLE, describeTrip.done);
    await expect(refusal).toHaveCount(0);
    await expect(fill(page)).toBeFocused();

    // Saved while a text is read: the form that was saved stays, and shows its
    // refusal also when the device's clock was set back meanwhile.
    await page.evaluate(() => {
      const now = Date.now;
      Date.now = () => now() - 60_000;
    });
    const reading = await hold(page, `**${READ}`);
    await fill(page).click();
    await reading.asked;
    await nameOf(page).click();
    await typeSlowly(page, "Mine");
    await button(page, form.save).click();
    await refusal.waitFor();
    await answer(page, reading, READ);
    await expect(nameOf(page)).toHaveValue("Mine");
    await refusal.waitFor();

    // Read after the person left: nothing calls them back.
    const late = await hold(page, `**${READ}`);
    await fill(page).click();
    await late.asked;
    await navigate(page, en, "trips");
    await answer(page, late, READ);
    await expect(page).toHaveURL(/\/trips$/);
  });
});

test.describe("a session that ends", () => {
  test.use({ expected: [/^401 /] });

  test("a text and its trip are there for the same person only", async ({
    page,
    admin,
  }) => {
    const other = await admin.guest(page);
    const username = await admin.guest(page);
    await page.clock.install();
    await open(page);
    // Old enough to be read again, which finds the session gone.
    await page.clock.runFor("00:31");
    let release = () => {};
    const late = new Promise<void>((resolve) => (release = resolve));
    let arrived = () => {};
    const isRead = new Promise<void>((resolve) => (arrived = resolve));
    await page.route(
      `**${READ}`,
      async (route) => {
        const response = await route.fetch();
        arrived();
        await late;
        await route.fulfill({ response });
      },
      { times: 1 },
    );
    await box(page).fill(EXAMPLE);
    await fill(page).click();
    await isRead;
    await page.context().clearCookies();
    await comeBack(page);
    await page.getByText(en.auth.sessionEnded).waitFor();
    // The answer comes while sign-in hides the page, which says nothing then.
    await answer(page, { release }, READ);
    await expect(page.locator(SPEAKER)).toBeEmpty({ timeout: 1000 });
    await signIn(page, username);
    await chip(page, "FNC").waitFor();
    await inPage(page, describeTrip.done).waitFor();
    await expect(box(page)).toHaveValue(EXAMPLE);

    await page.context().clearCookies();
    await fill(page).click();
    await page.getByText(en.auth.sessionEnded).waitFor();
    await signIn(page, other);
    await arrive(page, "/trips", en.trips.title);
    await page.locator('main a[href="/trips/new"]').first().click();
    await arrive(page, "/trips/new", form.addTitle);
    await expect(box(page)).toHaveValue("");
    await expect(chip(page, "FNC")).toHaveCount(0);
  });
});
