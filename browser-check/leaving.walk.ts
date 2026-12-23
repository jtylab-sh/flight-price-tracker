// Where a save leads: a person who does not wait for its answer.
import type { Page } from "@playwright/test";
import { MADEIRA } from "../scripts/demo.ts";
import { SIGNED_OUT, test } from "./guests.ts";
import { arrive, choose, hold, navigate } from "./hands.ts";
import { SETTINGS, addTrip, answer, button, elsewhere, read } from "./saves.ts";
import { en, expect } from "./watch.ts";

const { explore, notifications, trip } = en;
const form = en.tripForm;

test.use({ storageState: SIGNED_OUT });

test("a trip page left during a save stays left", async ({ page, admin }) => {
  await admin.guest(page);
  const id = await addTrip(page);
  const other = await addTrip(page, "Another trip");
  const address = `/api/trips/${id}`;
  const back = (steps: number) =>
    page.evaluate((delta) => history.go(delta), -steps);
  const openOther = async () => {
    await navigate(page, en, "trips");
    await page.getByRole("link", { name: /Another trip/ }).click();
    await arrive(page, `/trips/${other}`, "Another trip");
  };

  // Saved once by Enter held down.
  await page.goto(`/trips/${id}/edit`);
  expect(await holdEnter(page)).toBe(1);
  await arrive(page, `/trips/${id}`, MADEIRA.name);

  // An edit saved after the person went to Settings.
  await page.goto(`/trips/${id}/edit`);
  const name = page.getByLabel(form.name, { exact: true });
  await name.waitFor();
  const edit = await hold(page, `**${address}`);
  await button(page, form.save).click();
  await edit.asked;
  await navigate(page, en, "settings");
  const urls = page.getByLabel(notifications.urls, { exact: true });
  await urls.click();
  await urls.pressSequentially("half typed");
  await answer(page, edit, address);
  await expect(page).toHaveURL(/\/settings$/);
  await expect(urls).toHaveValue("half typed");

  // From one trip's form straight to another's: each has its own values.
  await page.goto(`/trips/${id}/edit`);
  await name.waitFor();
  await openOther();
  await page.getByRole("link", { name: trip.edit, exact: true }).click();
  await expect(name).toHaveValue("Another trip");
  await back(3);
  await arrive(page, `/trips/${id}/edit`, form.editTitle);
  await expect(name).toHaveValue(MADEIRA.name);

  // A trip deleted after the person went back to the first one.
  await page.goto(`/trips/${id}`);
  await openOther();
  const remove = await startDelete(page, `/api/trips/${other}`);
  await back(2);
  await arrive(page, `/trips/${id}`, MADEIRA.name);
  await answer(page, remove, `/api/trips/${other}`);
  await arrive(page, `/trips/${id}`, MADEIRA.name);

  // One deleted while the next page's code is on its way.
  await page.goto(`/trips/${id}`);
  const code = await hold(page, /\/assets\/ExplorePage.*\.js$/);
  const last = await startDelete(page, address);
  const nav = page.getByRole("navigation");
  await nav.getByRole("link", { name: en.nav.explore, exact: true }).click();
  await code.asked;
  await answer(page, last, address);
  code.release();
  await arrive(page, "/explore", explore.title);
});

/**
 * Holds Enter down in the trip form, also while the trip's page is on its
 * way after the save: how many saves that sent.
 */
async function holdEnter(page: Page) {
  const code = await hold(page, /\/assets\/TripPage.*\.js$/);
  let sent = 0;
  page.on("request", (request) => {
    if (/POST|PATCH/.test(request.method())) sent += 1;
  });
  await page.getByLabel(form.name, { exact: true }).click();
  const saved = page.waitForResponse((response) =>
    /POST|PATCH/.test(response.request().method()),
  );
  await page.keyboard.down("Enter");
  await saved;
  for (let repeat = 0; repeat < 10; repeat++) {
    await page.keyboard.down("Enter");
    await page.waitForTimeout(50);
  }
  await page.keyboard.up("Enter");
  code.release();
  return sent;
}

/** Deletes the trip on screen, the answer held, and closes the question. */
async function startDelete(page: Page, address: string) {
  await button(page, trip.delete).click();
  const remove = await hold(page, `**${address}`);
  await page
    .getByRole("alertdialog")
    .getByRole("button", { name: trip.deleteConfirm })
    .click();
  await remove.asked;
  await page.keyboard.press("Escape");
  return remove;
}

test("a new trip is added once, and does not call the person back", async ({
  page,
  admin,
}) => {
  await admin.guest(page);
  const track = async () => {
    await page.locator("section[aria-busy=false] li button").first().click();
    await page.getByRole("link", { name: explore.track }).click();
    await arrive(page, "/trips/new", form.addTitle);
  };

  // One default changed elsewhere since the app read them, the other here.
  await page.goto("/settings");
  await page.getByLabel(notifications.urls, { exact: true }).waitFor();
  await elsewhere(page, "PUT", SETTINGS, { weeklyDigest: false });
  await navigate(page, en, "explore");
  await page.getByLabel(explore.from, { exact: true }).fill("MXP");
  await page.getByRole("option").first().click();
  await track();
  await page.getByText(form.newLowAlerts, { exact: true }).click();
  expect(await holdEnter(page)).toBe(1);
  await page.waitForURL(/\/trips\/\d+$/);
  const trips = await read<object[]>(page, "/api/trips");
  expect(trips).toMatchObject([{ newLowAlerts: false, weeklyDigest: false }]);

  // Saved after the person went back to Explore.
  await page.goto("/explore?from=MXP");
  await track();
  const create = await hold(page, "**/api/trips");
  await button(page, form.save).click();
  await create.asked;
  await navigate(page, en, "explore");
  await answer(page, create, "/api/trips");
  await expect(page).toHaveURL(/\/explore/);
});

test("Explore: a list in a low window, and a search left behind", async ({
  page,
  admin,
}) => {
  await admin.guest(page);
  await page.goto("/explore?from=MXP");
  // Longer than the window: it scrolls to its end.
  const size = page.viewportSize()!;
  await page.setViewportSize({ width: size.width, height: 420 });
  await choose(page, explore.month, 11);
  await page.setViewportSize(size);

  // A price typed, then another page: no search leads back.
  const price = page.getByLabel(explore.maxPrice, { exact: true });
  await price.click();
  await price.pressSequentially("300");
  const list = await hold(page, /\/assets\/TripsPage.*\.js$/);
  const nav = page.getByRole("navigation");
  await nav.getByRole("link", { name: en.nav.trips, exact: true }).click();
  await list.asked;
  await page.waitForTimeout(1_000);
  list.release();
  await arrive(page, "/trips", en.trips.title);
});
