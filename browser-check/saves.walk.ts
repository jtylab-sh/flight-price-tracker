// What a save changes, and where it leads: the same account changed on
// another device meanwhile, and a person who does not wait for the answer.
import type { Locator, Page } from "@playwright/test";
import { MADEIRA } from "../scripts/demo.ts";
import { SIGNED_OUT, test } from "./guests.ts";
import { arrive, choose, comeBack, hold, navigate } from "./hands.ts";
import { en, expect } from "./watch.ts";

const { airlines, airports, explore, notifications, trip } = en;
const form = en.tripForm;

const BLOCKED = "/api/me/blocked-airlines";
const SETTINGS = "/api/me/notifications";
const PASSKEY = "/api/me/passkeys/challenge";

test.use({ storageState: SIGNED_OUT });

const button = (page: Page, name: string | RegExp) =>
  page.getByRole("button", { name, exact: true });

/** A change made on another device of the account. */
async function elsewhere(
  page: Page,
  method: "PUT" | "PATCH",
  address: string,
  data: object,
) {
  const answer = await page.request.fetch(address, { method, data });
  expect(answer.ok(), `${method} ${address}`).toBe(true);
}

const read = async <T>(page: Page, address: string) =>
  (await (await page.request.get(address)).json()) as T;

/** A trip that is not checked, so that nothing reads it again by itself. */
async function addTrip(page: Page) {
  const added = await page.request.post("/api/trips", {
    data: { ...MADEIRA, paused: true },
  });
  const { trip } = (await added.json()) as { trip: { id: number } };
  return trip.id;
}

async function replace(field: Locator, text: string) {
  await field.click();
  await field.press("ControlOrMeta+a");
  await field.pressSequentially(text);
}

/** Lets a held answer arrive, and the page do what it does with it. */
async function answer(
  page: Page,
  held: { release: () => void },
  address: string,
) {
  const answered = page.waitForResponse(`**${address}`);
  held.release();
  await answered;
  await page.waitForTimeout(500);
}

test("airlines and choices changed on two devices are all kept", async ({
  page,
  admin,
}) => {
  await admin.guest(page);
  await page.clock.install();
  await page.goto("/settings");
  const search = page.getByLabel(airlines.search, { exact: true });
  await search.waitFor();
  await elsewhere(page, "PUT", BLOCKED, {
    airlines: ["FR"],
    safetyLists: ["eu"],
  });
  await elsewhere(page, "PUT", SETTINGS, { weeklyDigest: false });

  await search.click();
  await search.pressSequentially("U2");
  await button(page, "easyJet (U2)").click();
  await button(page, "Remove easyJet").waitFor();
  await button(page, "Remove Ryanair").waitFor();
  const lists = page.getByRole("group", { name: airlines.lists });
  await expect(lists.getByRole("checkbox")).toBeChecked();
  const defaults = page.getByRole("group", { name: notifications.defaults });
  await defaults.getByText(notifications.newLow, { exact: true }).click();
  for (const box of await defaults.getByRole("checkbox").all())
    await expect(box).not.toBeChecked();
  const saved = await read<object>(page, SETTINGS);
  expect(saved).toMatchObject({ newLowAlerts: false, weeklyDigest: false });

  // A read answered before a change arrives after it.
  let release = () => {};
  const released = new Promise<void>((resolve) => (release = resolve));
  await page.route(`**${BLOCKED}`, async (route) => {
    if (route.request().method() !== "GET") return route.fallback();
    const response = await route.fetch();
    await released;
    await route.fulfill({ response });
  });
  await page.clock.runFor("00:31");
  const asked = page.waitForRequest(`**${BLOCKED}`);
  await comeBack(page);
  await asked;
  await button(page, "Remove Ryanair").click();
  await button(page, "Remove Ryanair").waitFor({ state: "hidden" });
  await answer(page, { release }, BLOCKED);
  await expect(button(page, "Remove Ryanair")).toHaveCount(0);
});

test.describe("one field sent once, with what is in it", () => {
  // Refused by the walk itself: no browser prompt opens.
  test.use({ expected: [/^503 POST .*challenge$/] });

  test("notification addresses and a passkey's name", async ({
    page,
    admin,
  }) => {
    await admin.guest(page);
    const urls = { urls: ["ntfy://127.0.0.1/one"] };
    await elsewhere(page, "PUT", SETTINGS, urls);
    await page.goto("/settings");
    const field = page.getByLabel(notifications.urls, { exact: true });
    await field.click();
    await field.press("Enter");
    await button(page, notifications.replace).click();
    await page.getByText(notifications.required, { exact: true }).waitFor();
    const kept = await read<{ maskedUrls: string[] }>(page, SETTINGS);
    expect(kept.maskedUrls).toHaveLength(1);

    await replace(field, "ntfy://127.0.0.1/two");
    const save = await hold(page, `**${SETTINGS}`);
    await button(page, notifications.replace).click();
    await save.asked;
    await field.click();
    await field.press("End");
    await field.press("Enter");
    await field.pressSequentially("ntfy://127.0.0.1/three");
    await answer(page, save, SETTINGS);
    await expect(field).toHaveValue(
      "ntfy://127.0.0.1/two\nntfy://127.0.0.1/three",
    );

    let asked = 0;
    let refuse = () => {};
    const refused = new Promise<void>((resolve) => (refuse = resolve));
    await page.route(`**${PASSKEY}`, async (route) => {
      asked += 1;
      await refused;
      await route.fulfill({ status: 503, json: {} });
    });
    const name = page.getByLabel(en.passkeys.name, { exact: true });
    await name.click();
    await name.pressSequentially("Laptop");
    await name.press("Enter");
    await page.getByText(en.passkeys.waiting, { exact: true }).waitFor();
    await name.press("Enter");
    await answer(page, { release: refuse }, PASSKEY);
    expect(asked).toBe(1);
  });
});

test.describe("a trip edited on two devices", () => {
  test.use({ expected: [/^422 PATCH /] });

  test("keeps both edits, or says why not", async ({ page, admin }) => {
    await admin.guest(page);
    const id = await addTrip(page);
    const address = `/api/trips/${id}`;
    await page.clock.install();
    await page.goto(`/trips/${id}`);
    const edit = page.getByRole("link", { name: trip.edit, exact: true });
    await edit.waitFor();
    // Before the form opens, from the copy the page has, then while it is open.
    await elsewhere(page, "PATCH", address, { name: "Changed elsewhere" });
    await edit.click();
    const name = page.getByLabel(form.name, { exact: true });
    await expect(name).toHaveValue(MADEIRA.name);
    const longest = page.getByLabel(form.maxDays, { exact: true });
    await elsewhere(page, "PATCH", address, {
      origins: { remove: ["LIN"] },
    });
    await page.clock.runFor("00:31");
    const reread = page.waitForResponse(`**${address}`);
    await comeBack(page);
    await reread;

    // Kept as typed, and said on Save.
    await page.getByRole("button", { name: /^Remove BGY/ }).click();
    await replace(longest, "300");
    const to = page.getByRole("combobox", { name: form.destinations });
    await to.click();
    await to.pressSequentially("OPO");
    await to.press("Tab");
    const save = button(page, form.save);
    await save.click();
    const { problems } = form;
    const tooLong = problems.out_of_range.replace("{max}", "30");
    await page.getByText(tooLong, { exact: true }).waitFor();
    await page.getByText(airports.notPicked, { exact: true }).waitFor();
    await expect(longest).toHaveValue("300 days");
    await replace(longest, "6");
    await save.click();
    await expect(to).toBeFocused();
    await to.press("Escape");
    await save.click();
    await arrive(page, /^\/trips\/\d+$/, "Changed elsewhere");
    const { trip: edited } = await read<{ trip: object }>(page, address);
    expect(edited).toMatchObject({
      origins: ["MXP"],
      destinations: MADEIRA.destinations,
      minStayDays: MADEIRA.minStayDays,
      maxStayDays: 6,
    });

    // Two changes that do not fit together: refused, and shown on reopening.
    await edit.click();
    await longest.waitFor();
    await elsewhere(page, "PATCH", address, {
      minStayDays: 2,
      maxStayDays: 3,
    });
    const shortest = page.getByLabel(form.minDays, { exact: true });
    await replace(shortest, "6");
    await save.click();
    await page.getByText(form.refused, { exact: true }).waitFor();
    await page.getByRole("link", { name: form.cancel, exact: true }).click();
    await edit.click();
    await expect(shortest).toHaveValue("2 days");
    await expect(longest).toHaveValue("3 days");
  });
});

test("a page left during a save stays left", async ({ page, admin }) => {
  await admin.guest(page);
  const id = await addTrip(page);
  const address = `/api/trips/${id}`;

  // An edit saved after the person went to Settings.
  await page.goto(`/trips/${id}/edit`);
  await page.getByLabel(form.name, { exact: true }).waitFor();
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

  // A trip deleted while the next page's code is on its way.
  await page.goto(`/trips/${id}`);
  const code = await hold(page, /\/assets\/ExplorePage.*\.js$/);
  await button(page, trip.delete).click();
  const remove = await hold(page, `**${address}`);
  await page
    .getByRole("alertdialog")
    .getByRole("button", { name: trip.deleteConfirm })
    .click();
  await remove.asked;
  await page.keyboard.press("Escape");
  const nav = page.getByRole("navigation");
  await nav.getByRole("link", { name: en.nav.explore, exact: true }).click();
  await code.asked;
  await answer(page, remove, address);
  code.release();
  await arrive(page, "/explore", explore.title);

  // A list longer than the window scrolls to its end.
  const size = page.viewportSize()!;
  await page.setViewportSize({ width: size.width, height: 420 });
  await choose(page, explore.month, 11);
  await page.setViewportSize(size);

  // A new trip saved after the person went back to Explore, with a default
  // that changed elsewhere since the app read it.
  await page.goto("/settings");
  await urls.waitFor();
  await elsewhere(page, "PUT", SETTINGS, { weeklyDigest: false });
  await navigate(page, en, "explore");
  await page.getByLabel(explore.from, { exact: true }).fill("MXP");
  await page.getByRole("option").first().click();
  await page.locator("section[aria-busy=false] li button").first().click();
  await page.getByRole("link", { name: explore.track }).click();
  await arrive(page, "/trips/new", form.addTitle);
  const create = await hold(page, "**/api/trips");
  await button(page, form.save).click();
  await create.asked;
  await navigate(page, en, "explore");
  await answer(page, create, "/api/trips");
  await expect(page).toHaveURL(/\/explore/);
  const [added] = await read<object[]>(page, "/api/trips");
  expect(added).toMatchObject({ newLowAlerts: true, weeklyDigest: false });

  // A price typed, then another page: no search leads back to Explore.
  await page.goto("/explore?from=MXP");
  const price = page.getByLabel(explore.maxPrice, { exact: true });
  await price.click();
  await price.pressSequentially("300");
  const list = await hold(page, /\/assets\/TripsPage.*\.js$/);
  await nav.getByRole("link", { name: en.nav.trips, exact: true }).click();
  await list.asked;
  await page.waitForTimeout(1_000);
  list.release();
  await arrive(page, "/trips", en.trips.title);
});
