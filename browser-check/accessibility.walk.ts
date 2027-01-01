import type { Locator, Page } from "@playwright/test";
import { MADEIRA } from "../scripts/demo.ts";
import type { components } from "../web/src/api/schema.d.ts";
import { SIGNED_OUT, test } from "./guests.ts";
import {
  arrive,
  choose,
  escapeList,
  Held,
  hold,
  inPage,
  selectOf,
  SPEAKER,
} from "./hands.ts";
import {
  addTrip,
  button,
  elsewhere,
  read,
  replace,
  SETTINGS,
} from "./saves.ts";
import { en, expect } from "./watch.ts";

const { notifications, tripForm: form } = en;

/** What `target` looks like, with the pointer away from it. */
async function look(page: Page, target: Locator) {
  await page.mouse.move(0, 0);
  return target.screenshot({ animations: "disabled" });
}

/** Does `step`, which must change what `target` looks like. */
async function changes(
  page: Page,
  what: string,
  target: Locator,
  step: () => Promise<void>,
) {
  const before = await look(page, target);
  await step();
  const after = await look(page, target);
  expect.soft(before.equals(after), `${what} looks the same`).toBe(false);
}

/** Draws `target` with other styles, to see whether its own show at all. */
const restyle = (target: Locator, css: string) =>
  target.evaluate((element: HTMLElement, css) => {
    element.style.cssText += css;
  }, css);

test("high contrast shows what is ticked, chosen and typed in", async ({
  page,
}) => {
  await page.emulateMedia({ forcedColors: "active" });
  // The middle of a month, which has days that are over and days to come.
  await page.clock.setFixedTime("2027-01-15T12:00:00Z");
  await page.goto("/trips/new");
  await arrive(page, "/trips/new", form.addTitle);

  const oneWay = page.locator("label", { hasText: form.types.one_way });
  await changes(page, "a chosen radio", oneWay, () => oneWay.click());

  await page.locator("summary", { hasText: en.filters.title }).click();
  const weekday = page
    .getByRole("group", { name: en.filters.leaveOn })
    .locator("label")
    .first();
  const box = weekday.locator("input + span");
  await changes(page, "no box", weekday, () =>
    restyle(box, "visibility: hidden"),
  );
  await restyle(box, "visibility: visible");
  await changes(page, "a ticked box", weekday, () => weekday.click());

  const window = page.getByRole("group", { name: form.window, exact: true });
  const part = window.getByRole("spinbutton").first();
  await changes(page, "the focused part of a day", part, () => part.focus());
  // Without this Chromium draws a box over the text, in the text's colour.
  await expect.soft(part).toHaveCSS("forced-color-adjust", "none");

  const calendar = page.getByRole("dialog");
  const day = (number: string) =>
    calendar
      .locator("[role=button]:not([data-outside-month])")
      .filter({ hasText: new RegExp(`^${number}$`) });
  await window.getByRole("button", { name: form.openCalendar }).click();
  await day("14").waitFor();
  await changes(page, "a day to come", day("14"), () =>
    restyle(day("14"), "color: CanvasText"),
  );
  const popover = page.locator("[data-trigger]", { has: calendar });
  await changes(page, "a calendar without an edge", popover, () =>
    restyle(popover, "outline: none"),
  );
  await calendar.getByRole("button", { name: form.nextMonth }).click();
  for (const number of ["10", "12", "24"]) await day(number).waitFor();
  const between = await look(page, day("12"));
  await changes(page, "the first day", day("10"), () => day("10").click());
  await day("24").click();
  await calendar.waitFor({ state: "hidden" });
  // Opens on the month of the first day.
  await window.getByRole("button", { name: form.openCalendar }).click();
  await day("12").waitFor();
  const same = between.equals(await look(page, day("12")));
  expect.soft(same, "a chosen day looks the same").toBe(false);
  await expect.soft(day("12")).toHaveCSS("forced-color-adjust", "none");
});

test("the calendar's first and last day show the focus", async ({ page }) => {
  await page.goto("/trips");
  await page.getByRole("link", { name: MADEIRA.name, exact: true }).click();
  await arrive(page, /^\/trips\/\d+$/, MADEIRA.name);
  await page.getByRole("link", { name: en.trip.edit, exact: true }).click();
  await arrive(page, /^\/trips\/\d+\/edit$/, form.editTitle);
  await page.getByRole("button", { name: form.openCalendar }).focus();
  await page.keyboard.press("Enter");

  const focused = page.getByRole("dialog").locator("[role=button]:focus");
  const ringShows = async (end: string) => {
    await expect(focused).toHaveAttribute(`data-selection-${end}`);
    const [ring, fill] = await focused.evaluate((day) => {
      const { outlineColor, backgroundColor } = getComputedStyle(day);
      return [outlineColor, backgroundColor];
    });
    expect.soft(ring, `the ring on the ${end} of the range`).not.toBe(fill);
  };
  await ringShows("start");
  // The window is six weeks long.
  for (let week = 0; week < 6; week++) await page.keyboard.press("ArrowDown");
  await ringShows("end");
});

test("a dialog says what it asks, and scrolls when zoomed in", async ({
  page,
}) => {
  await page.goto("/trips");
  await page.getByRole("link", { name: MADEIRA.name, exact: true }).click();
  await arrive(page, /^\/trips\/\d+$/, MADEIRA.name);
  // A window of 1280 by 720 at 400%.
  await page.setViewportSize({ width: 320, height: 180 });
  await page.getByRole("button", { name: en.trip.delete, exact: true }).click();

  const dialog = page.getByRole("alertdialog", { name: en.trip.deleteTitle });
  await expect.soft(dialog).toHaveAccessibleDescription(en.trip.deleteBody);

  const cancel = dialog.getByRole("button", { name: en.trip.cancel });
  const remove = dialog.getByRole("button", { name: en.trip.deleteConfirm });
  const title = dialog.getByRole("heading");
  const inSight = (target: Locator) =>
    expect.soft(target).toBeInViewport({ ratio: 1, timeout: 2000 });
  await inSight(title);
  for (const button of [cancel, remove]) {
    await page.keyboard.press("Tab");
    await expect(button).toBeFocused();
    await inSight(button);
  }
  await page.mouse.move(160, 90);
  await page.mouse.wheel(0, -1000);
  await inSight(title);
  await page.mouse.wheel(0, 1000);
  await inSight(cancel);
  await inSight(remove);
  await page.keyboard.press("Escape");
  await dialog.waitFor({ state: "hidden" });
});

test.describe("a key with a long name", () => {
  test.use({ storageState: SIGNED_OUT });

  test("is revoked in a narrow window, in high contrast", async ({
    page,
    admin,
  }) => {
    await admin.guest(page);
    // The longest, without a break.
    const name = "W".repeat(64);
    const data = { name, kind: "read" };
    const answer = await page.request.post("/api/me/api-keys", { data });
    expect(answer.ok(), "a key made").toBe(true);
    await page.emulateMedia({ forcedColors: "active" });
    await page.setViewportSize({ width: 320, height: 640 });
    await page.goto("/settings");
    await page.getByRole("button", { name: `Revoke ${name}` }).click();

    const dialog = page.getByRole("alertdialog");
    for (const button of await dialog.getByRole("button").all())
      await expect.soft(button).toBeInViewport({ ratio: 1 });
    const surface = dialog.locator("..");
    await changes(page, "a dialog without an edge", surface, () =>
      restyle(surface, "outline: none"),
    );
  });
});

/**
 * Notes what a screen reader says by itself from here on: an alert that
 * appears or changes, and each line added to the place the app speaks from,
 * but nothing that is hidden from it. The function it gives does `step`, which
 * must make it say `words`, once, and nothing since the step before.
 */
async function listen(page: Page) {
  const said = await page.evaluateHandle((speaker) => {
    const said: string[] = [];
    const known = new Map<Element, string>();
    const hear = () => {
      for (const line of document.querySelectorAll(
        `${speaker} > *, [role=alert]`,
      )) {
        if (line.closest("[inert], [aria-hidden=true]")) {
          known.delete(line);
          continue;
        }
        const words = line.textContent.trim();
        if (words && words !== known.get(line)) said.push(words);
        known.set(line, words);
      }
      for (const line of known.keys())
        if (!line.isConnected) known.delete(line);
    };
    hear();
    said.length = 0;
    new MutationObserver(hear).observe(document.body, {
      subtree: true,
      childList: true,
      characterData: true,
      attributeFilter: ["inert", "aria-hidden"],
    });
    return said;
  }, SPEAKER);
  let heard = 0;
  return async (step: () => Promise<void>, ...words: string[]) => {
    // There before its words, in reach, and nothing else would say them too.
    await expect(
      page.locator(`${SPEAKER}:not([inert], [aria-hidden=true])`),
    ).toHaveCount(1);
    await expect(page.locator("#root [role=status]")).toHaveCount(0);
    await step();
    const news = async () => (await said.jsonValue()).slice(heard);
    await expect.poll(news).toEqual(words);
    heard += words.length;
  };
}

/**
 * The page is out of reach whole, behind what is open. Not by role: Playwright
 * finds what is `inert`.
 */
const isBehind = (page: Page) =>
  expect(page.locator("#root")).toHaveAttribute("inert");

/** Opens Edit trip. Nothing is saved there: other walks use this trip. */
async function editMadeira(page: Page) {
  await page.goto("/trips");
  await page.getByRole("link", { name: MADEIRA.name, exact: true }).click();
  await arrive(page, /^\/trips\/\d+$/, MADEIRA.name);
  await page.getByRole("link", { name: en.trip.edit, exact: true }).click();
  await arrive(page, /^\/trips\/\d+\/edit$/, form.editTitle);
}

test("an edited trip says what saving clears, once", async ({ page }) => {
  await editMadeira(page);
  const boxes = (name: string) => page.getByRole("group", { name });
  const weekdays = boxes(en.filters.leaveOn).locator("label");
  const notify = boxes(form.notify);
  await notify.waitFor();

  const says = await listen(page);
  await says(() => weekdays.nth(0).click(), form.restarts);
  await says(() => weekdays.nth(2).click());
  await says(async () => {
    for (const box of await notify.getByRole("checkbox").all())
      if (await box.isChecked()) await box.press("Space");
  }, form.notifyNone);
});

test.describe("a trip without notifications", () => {
  test.use({ storageState: SIGNED_OUT });

  test("is not heard as Edit trip opens", async ({ page, admin }) => {
    await admin.guest(page);
    const trip = `/trips/${await addTrip(page)}`;
    const off = { newLowAlerts: false, weeklyDigest: false };
    await elsewhere(page, "PATCH", `/api${trip}`, off);
    await page.goto(`${trip}/edit`);
    await inPage(page, form.notifyNone).waitFor();
    const weekdays = page.getByRole("group", { name: en.filters.leaveOn });
    const monday = weekdays.locator("label").first();
    await monday.click();
    const speaker = page.locator(SPEAKER);
    await speaker.getByText(form.restarts).waitFor();
    // All that was said since the page opened. Read once: words go by themselves.
    expect(await speaker.textContent()).toBe(form.restarts);
    // No longer true, it is taken back at once, not seconds later.
    await monday.click();
    await expect(speaker).toBeEmpty({ timeout: 3000 });
  });
});

test("an edited trip is heard while a list is open or closes", async ({
  page,
}) => {
  // The browser refuses the place only when the walk says so.
  await page.addInitScript(() => {
    navigator.geolocation.getCurrentPosition = (_, refuse) => {
      const error = { code: 1 } as GeolocationPositionError;
      addEventListener("refuse", () => refuse?.(error), { once: true });
    };
  });
  await editMadeira(page);
  const { stops } = en.filters;
  const list = page.getByRole("listbox");

  const says = await listen(page);
  // The trip has one stop at most, the list's third choice.
  await says(async () => {
    await selectOf(page, stops).press("Enter");
    await expect(list.getByRole("option", { selected: true })).toBeFocused();
    await page.keyboard.press("ArrowUp");
    await page.keyboard.press("Enter");
    await list.waitFor({ state: "hidden" });
  }, form.restarts);
  await says(() => choose(page, stops, 2));
  await says(() => choose(page, stops, 0), form.restarts);

  await button(page, en.airports.useLocation).click();
  await page.getByLabel(form.origins, { exact: true }).press("r");
  await list.waitFor();
  await says(async () => {
    await page.evaluate(() => dispatchEvent(new Event("refuse")));
  }, en.airports.location.denied);
  await says(() => escapeList(page));
});

test.describe("a press that closes the airport list counts at once", () => {
  test.use({ hasTouch: true });

  const openAirports = async (page: Page) => {
    await page.getByLabel(form.origins, { exact: true }).press("o");
    await page.getByRole("listbox").waitFor();
  };

  test("another kind of trip, by mouse", async ({ page }) => {
    await editMadeira(page);
    const oneWay = page.locator("label", { hasText: form.types.one_way });
    const says = await listen(page);
    await openAirports(page);
    await says(() => oneWay.click(), form.restartsType);
  });

  test("the last notification, by touch", async ({ page }) => {
    await editMadeira(page);
    // Not by role: the open list hides the page from `getByRole` too.
    const box = (name: string) => page.locator("label", { hasText: name });
    await box(form.newLowAlerts).locator("input").setChecked(true);
    await box(form.weeklyDigest).locator("input").setChecked(false);
    const says = await listen(page);
    await openAirports(page);
    await says(() => box(form.newLowAlerts).tap(), form.notifyNone);
  });
});

test.describe("an answer that comes late", () => {
  test.use({ storageState: SIGNED_OUT });

  const focused = (page: Page) => page.locator("[role=option]:focus");

  const beNearMilan = (page: Page) =>
    page.addInitScript(() => {
      const coords = { latitude: 45.46, longitude: 9.19 };
      navigator.geolocation.getCurrentPosition = (found) =>
        found({ coords } as GeolocationPosition);
    });

  /** The list of airports itself, not the small files of the same name. */
  const holdAirports = async (page: Page) => {
    const airports = new Held("the airports");
    await page.route(/\/assets\/airports-.*\.js$/, async (route) => {
      const response = await route.fetch();
      if ((await response.body()).length > 100_000) {
        airports.came();
        await airports.released;
      }
      await route.fulfill({ response });
    });
    return airports;
  };

  /**
   * Scrolls `below` to the top of the window, so that what is above it is out
   * of sight. The function it gives does `step`, which must bring `words`
   * there and leave `below` where it is.
   */
  const readFrom = async (page: Page, below: Locator) => {
    await below.evaluate((element) => element.scrollIntoView());
    const place = async () => Math.round((await below.boundingBox())!.y);
    const before = await place();
    return async (step: () => Promise<void>, words: string) => {
      const line = inPage(page, words);
      await expect(line).toHaveCount(0);
      await step();
      await line.waitFor();
      await expect.poll(place).toBe(before);
    };
  };

  /**
   * Opens a select's list, by keyboard: a pointer focuses what comes under it
   * as the list moves. The function it gives fails if the page has had the
   * focus since, however short, or if the next key does not go to the list.
   */
  const openList = async (page: Page, label: string) => {
    await selectOf(page, label).press("Enter");
    await expect(focused(page)).toHaveAttribute("aria-selected", "true");
    const taken = await page.evaluateHandle(() => {
      const taken: string[] = [];
      document.querySelector("main")!.addEventListener("focusin", (event) => {
        taken.push((event.target as Element).tagName);
      });
      return taken;
    });
    return async () => {
      await page.keyboard.press("ArrowDown");
      await expect(focused(page)).toHaveAttribute("aria-selected", "false");
      expect(await taken.jsonValue()).toEqual([]);
    };
  };

  test("does not close a list with a new key", async ({ page, admin }) => {
    await admin.guest(page);
    await page.goto("/settings");
    const name = page.getByLabel(en.apiKeys.name, { exact: true });
    await name.fill("Late");
    const made = await hold(page, /\/api\/me\/api-keys$/);
    await name.press("Enter");
    await made.asked;
    const listGoesOn = await openList(page, en.theme.label);
    const scrolled = await page.evaluate(() => scrollY);
    made.release();
    await page.getByLabel(en.apiKeys.key, { exact: true }).waitFor();
    await listGoesOn();
    expect(await page.evaluate(() => scrollY)).toBe(scrolled);
  });

  test("does not close a list with the airports nearby", async ({
    page,
    admin,
  }) => {
    await admin.guest(page);
    await beNearMilan(page);
    const airports = await holdAirports(page);
    await page.goto("/explore", { waitUntil: "commit" });
    await button(page, en.airports.useLocation).click();
    await inPage(page, en.airports.loading).waitFor();
    await airports.asked;
    const listGoesOn = await openList(page, en.explore.month);
    airports.release();
    await page.getByText(en.airports.nearbyTitle).waitFor();
    await listGoesOn();
  });

  const SHORT = 500;

  test("does not move Add trip with a refused place", async ({
    page,
    admin,
  }) => {
    await admin.guest(page);
    await page.setViewportSize({ ...page.viewportSize()!, height: SHORT });
    await page.addInitScript(() => {
      navigator.geolocation.getCurrentPosition = (_, refuse) => {
        const error = { code: 1 } as GeolocationPositionError;
        addEventListener("refuse", () => refuse?.(error), { once: true });
      };
    });
    await page.goto("/trips/new");
    await button(page, en.airports.useLocation).click();
    const stays = await readFrom(page, selectOf(page, form.interval));
    await stays(async () => {
      await page.evaluate(() => dispatchEvent(new Event("refuse")));
    }, en.airports.location.denied);
  });

  test("does not move Add trip with the airports nearby", async ({
    page,
    admin,
  }) => {
    await admin.guest(page);
    await page.setViewportSize({ ...page.viewportSize()!, height: SHORT });
    await beNearMilan(page);
    const airports = await holdAirports(page);
    await page.goto("/trips/new", { waitUntil: "commit" });
    await button(page, en.airports.useLocation).click();
    await inPage(page, en.airports.loading).waitFor();
    await airports.asked;
    const stays = await readFrom(page, selectOf(page, form.interval));
    const listGoesOn = await openList(page, form.interval);
    await stays(async () => airports.release(), en.airports.nearbyTitle);
    await listGoesOn();
  });

  test("does not move Settings with what was sent or saved", async ({
    page,
    admin,
  }) => {
    await admin.guest(page);
    await elsewhere(page, "PUT", SETTINGS, { urls: ["ntfy://127.0.0.1/walk"] });
    for (const sent of ["test", "digest"])
      await page.route(`**${SETTINGS}/${sent}`, (route) =>
        route.fulfill({ json: { delivered: true } }),
      );
    await page.setViewportSize({ ...page.viewportSize()!, height: SHORT });
    await page.goto("/settings");
    // The last section to come, so that nothing else moves the page.
    await page.getByLabel(en.apiKeys.name, { exact: true }).waitFor();
    await expect(page.locator('main [class*="skeleton"]')).toHaveCount(0);

    const defaults = page.getByRole("group", { name: notifications.defaults });
    for (const [url, press, words] of [
      [
        `${SETTINGS}/test`,
        button(page, notifications.test),
        notifications.testDelivered,
      ],
      [SETTINGS, defaults.locator("label").first(), notifications.saved],
      [
        `${SETTINGS}/digest`,
        button(page, notifications.digestNow),
        notifications.digestDelivered,
      ],
    ] as const) {
      const answer = await hold(page, `**${url}`);
      await press.click();
      await answer.asked;
      const airlines = page.getByRole("heading", { name: en.airlines.title });
      const stays = await readFrom(page, airlines);
      await stays(async () => answer.release(), words);
    }
  });

  test("says behind a dialog that a check is requested", async ({
    page,
    admin,
  }) => {
    await admin.guest(page);
    const trip = `/trips/${await addTrip(page)}`;
    const saved = await read<{ trip: object }>(page, `/api${trip}`);
    const json = { ...saved, trip: { ...saved.trip, paused: false } };
    await page.route(`**/api${trip}`, (route) => route.fulfill({ json }));
    await page.route(`**/api${trip}/check`, (route) => route.fulfill({ json }));
    const requested = await hold(page, `**/api${trip}/check`);
    await page.goto(trip);
    await button(page, en.trip.checkNow).click();
    await requested.asked;
    await button(page, en.trip.delete).click();
    const dialog = page.getByRole("alertdialog");
    await dialog.waitFor();
    await isBehind(page);
    const says = await listen(page);
    await says(async () => requested.release(), en.trip.checkQueued);
    await says(async () => {
      await page.keyboard.press("Escape");
      await dialog.waitFor({ state: "hidden" });
    });
  });
});

test.describe("links that open a new tab", () => {
  test.use({ storageState: SIGNED_OUT });

  // Made up: a real check waits for those of the other walks' trips.
  const OPTION = {
    origin: "MXP",
    destination: "FNC",
    departureDate: MADEIRA.earliestDeparture,
    returnDate: MADEIRA.latestReturn,
    returnOrigin: null,
    returnDestination: null,
    price: { amount: 9800, currency: "EUR" },
    airline: null,
    airlineName: null,
    flightNumber: null,
    returnAirline: null,
    returnAirlineName: null,
    returnFlightNumber: null,
    stopsOut: 0,
    stopsBack: 0,
    durationOutMinutes: null,
    durationBackMinutes: null,
    source: "travelpayouts",
    bookingUrl: "https://example.com/",
    returnTicket: null,
    observedAt: new Date().toISOString(),
  } satisfies components["schemas"]["PriceOption"];

  test("show an icon, and say it only to a screen reader", async ({
    page,
    admin,
  }) => {
    await admin.guest(page);
    const words = en.app.newTab;
    const showsIcon = (link: Locator) =>
      expect.soft(link.locator("svg[aria-hidden=true]")).toBeVisible();
    const noTooltip = () => expect.soft(page.getByTitle(words)).toHaveCount(0);

    await page.goto("/settings");
    const list = page.getByRole("link", { name: en.airlines.listLinks.eu });
    await showsIcon(list);
    await expect
      .soft(list)
      .toHaveAccessibleName(`${en.airlines.listLinks.eu} ${words}`);
    await noTooltip();

    const trip = `/trips/${await addTrip(page)}`;
    const saved = await read<{ trip: object }>(page, `/api${trip}`);
    const json = {
      ...saved,
      trip: { ...saved.trip, best: OPTION },
      cheapest: [OPTION],
    };
    await page.route(`**/api${trip}`, (route) => route.fulfill({ json }));
    await page.goto(trip);
    const best = page
      .getByRole("region", { name: en.trip.bestNow })
      .getByRole("link");
    await showsIcon(best);
    await expect.soft(best).toHaveAccessibleName(`${en.trip.book} ${words}`);
    // Its name says what its tooltip says, so the words describe it.
    const option = page
      .getByRole("region", { name: en.trip.options })
      .getByRole("link");
    await showsIcon(option);
    await expect.soft(option).toHaveAccessibleDescription(words);
    await noTooltip();
  });
});

test.describe("someone's notifications", () => {
  test.use({
    storageState: SIGNED_OUT,
    expected: [/^4\d\d PUT .*\/me\/notifications$/],
  });

  test("say what came of each press, once", async ({ page, admin }) => {
    await admin.guest(page);
    // Its words change with the clock: an hour later it is one hour more.
    const at = new Date(Date.now() - 2.5 * 60 * 60_000).toISOString();
    const failedOnce = { at, error: "refused" };
    await page.route(`**${SETTINGS}`, async (route) => {
      if (route.request().method() !== "GET") return route.fallback();
      const response = await route.fetch();
      const settings = (await response.json()) as object;
      await route.fulfill({
        response,
        json: { ...settings, lastFailure: failedOnce },
      });
    });
    // The first is refused by the service, the second arrives.
    await page.route(`**${SETTINGS}/test`, (route) =>
      route.fulfill({ json: { delivered: false, error: "refused" } }),
    );
    await page.route(`**${SETTINGS}/digest`, (route) =>
      route.fulfill({ json: { delivered: true } }),
    );
    // Without this the page's clock could not be moved later.
    await page.clock.install();
    await page.goto("/settings");
    await arrive(page, "/settings", en.settings.title);

    // An old failure is there to read, and interrupts neither now nor later.
    const old = page.getByText(/^The last alert .* could not be delivered/);
    await old.waitFor();
    await expect.soft(old).not.toHaveRole("alert");
    const says = await listen(page);
    await says(() => page.clock.fastForward(60 * 60_000));

    const field = page.getByLabel(notifications.urls, { exact: true });
    const save = page.getByRole("button", { name: notifications.save });
    await replace(field, "json://127.0.0.1/walk");
    await says(() => save.click(), notifications.schemeNotAllowed);
    const docs = `${notifications.urlsDocs} ${en.app.newTab}`;
    const hint = `${notifications.urlsHint} ${docs}`;
    await expect
      .soft(field)
      .toHaveAccessibleDescription(`${hint} ${notifications.schemeNotAllowed}`);
    await replace(field, "ntfy://127.0.0.1/walk");
    // What changes above the field does not move it.
    await field.evaluate((element) => element.scrollIntoView());
    const place = await field.boundingBox();
    await says(() => save.click(), notifications.saved);
    expect.soft((await field.boundingBox())!.y).toBeCloseTo(place!.y, 0);
    await expect.soft(field).toHaveAccessibleDescription(hint);

    // The answers come while a list is open, which hides the page.
    const saysBehindList = async (
      url: string,
      press: Locator,
      words: string,
    ) => {
      const answer = await hold(page, `**${url}`);
      await press.click();
      await answer.asked;
      await selectOf(page, en.theme.label).click();
      await page.getByRole("listbox").waitFor();
      await isBehind(page);
      await says(async () => answer.release(), words);
      await says(() => escapeList(page));
    };
    await saysBehindList(
      `${SETTINGS}/test`,
      button(page, notifications.test),
      notifications.refused,
    );
    const defaults = page.getByRole("group", { name: notifications.defaults });
    await saysBehindList(
      SETTINGS,
      defaults.locator("label").first(),
      notifications.saved,
    );
    await saysBehindList(
      `${SETTINGS}/digest`,
      button(page, notifications.digestNow),
      notifications.digestDelivered,
    );

    // Refused once, "Remove all" says so in its dialog and nowhere else.
    await page.route(`**${SETTINGS}`, (route) =>
      route.request().method() === "PUT"
        ? route.fulfill({ status: 400 })
        : route.fallback(),
    );
    const dialog = page.getByRole("alertdialog");
    const remove = dialog.getByRole("button", { name: notifications.remove });
    await button(page, notifications.remove).click();
    await says(() => remove.click(), notifications.generic);
    await expect(page.getByText(notifications.generic)).toHaveCount(1);
    await says(async () => {
      await page.keyboard.press("Escape");
      await dialog.waitFor({ state: "hidden" });
    });
    // Tried again and closed at once, before the page shows that it is sent:
    // what comes is said beside the button.
    await button(page, notifications.remove).click();
    await says(async () => {
      await remove.evaluate(async (confirm: HTMLElement) => {
        confirm.click();
        await Promise.resolve();
        const escape = { key: "Escape", bubbles: true };
        confirm.dispatchEvent(new KeyboardEvent("keydown", escape));
      });
      await dialog.waitFor({ state: "hidden" });
    }, notifications.generic);
    await page.unroute(`**${SETTINGS}`);
    await button(page, notifications.remove).click();
    await says(() => remove.click(), notifications.saved);
  });
});
