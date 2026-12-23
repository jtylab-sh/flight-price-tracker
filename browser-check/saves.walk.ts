// What a save changes, with the same account changed on another device
// meanwhile.
import { MADEIRA } from "../scripts/demo.ts";
import { SIGNED_OUT, test } from "./guests.ts";
import { arrive, comeBack, hold } from "./hands.ts";
import {
  SETTINGS,
  addTrip,
  answer,
  button,
  elsewhere,
  lateRead,
  read,
  replace,
} from "./saves.ts";
import { en, expect } from "./watch.ts";

const { airlines, airports, notifications, trip } = en;
const form = en.tripForm;

const BLOCKED = "/api/me/blocked-airlines";
const PASSKEY = "/api/me/passkeys/challenge";

test.use({ storageState: SIGNED_OUT });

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
  const safety = page.getByRole("group", { name: airlines.lists });
  await expect(safety.getByRole("checkbox")).toBeChecked();
  const defaults = page.getByRole("group", { name: notifications.defaults });
  const newLow = defaults.getByText(notifications.newLow, { exact: true });
  await newLow.click();
  for (const box of await defaults.getByRole("checkbox").all())
    await expect(box).not.toBeChecked();
  const saved = await read<object>(page, SETTINGS);
  expect(saved).toMatchObject({ newLowAlerts: false, weeklyDigest: false });

  // Reads answered before a change arrive after it.
  const lists = await lateRead(page, BLOCKED);
  const choices = await lateRead(page, SETTINGS);
  await page.clock.runFor("00:31");
  await comeBack(page);
  await lists.asked;
  await choices.asked;
  await elsewhere(page, "PUT", BLOCKED, { airlines: { add: ["W4"] } });
  await button(page, "Remove Ryanair").click();
  await button(page, "Remove Wizz Air Malta").waitFor();
  await newLow.click();
  await expect(defaults.getByRole("checkbox").first()).toBeChecked();
  await answer(page, lists, BLOCKED);
  await answer(page, choices, SETTINGS);
  await expect(button(page, "Remove Ryanair")).toHaveCount(0);
  await expect(defaults.getByRole("checkbox").first()).toBeChecked();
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
    const people = page.getByLabel(en.filters.passengers, { exact: true });
    await replace(people, "15");
    const save = button(page, form.save);
    await save.click();
    const { problems } = form;
    const tooLong = problems.out_of_range.replace("{max}", "30");
    await page.getByText(tooLong, { exact: true }).waitFor();
    const tooMany = problems.passengersOutOfRange.replace("{max, number}", "9");
    await page.getByText(tooMany, { exact: true }).waitFor();
    const notPicked = page.getByText(airports.notPicked, { exact: true });
    await notPicked.waitFor();
    await expect(longest).toHaveValue("300 days");
    await replace(longest, "6");
    await replace(people, "3");
    // Not said again while the next one is typed.
    await replace(to, "Porto");
    await expect(notPicked).toHaveCount(0);
    await to.press("Tab");
    await save.click();
    await notPicked.waitFor();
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
      passengers: 3,
    });

    // Refused with nothing changed elsewhere: only the field says why.
    await edit.click();
    await longest.waitFor();
    const problem = {
      status: 422,
      detail: "refused by the walk",
      errors: [{ field: "name", code: "control_characters" }],
    };
    await page.route(`**${address}`, (route) =>
      route.request().method() === "PATCH"
        ? route.fulfill({ status: 422, json: problem })
        : route.fallback(),
    );
    const same = page.waitForResponse(
      (response) =>
        response.url().endsWith(address) &&
        response.request().method() === "GET",
    );
    await save.click();
    await page.getByText(problems.control_characters).waitFor();
    await same;
    await page.waitForTimeout(500);
    const refused = page.getByText(form.refused, { exact: true });
    await expect(refused).toHaveCount(0);
    await page.unroute(`**${address}`);

    // Two changes that do not fit together: refused, and shown on reopening.
    await elsewhere(page, "PATCH", address, {
      minStayDays: 2,
      maxStayDays: 3,
    });
    const shortest = page.getByLabel(form.minDays, { exact: true });
    await replace(shortest, "6");
    await save.click();
    await refused.waitFor();
    await page.getByRole("link", { name: form.cancel, exact: true }).click();
    await edit.click();
    await expect(shortest).toHaveValue("2 days");
    await expect(longest).toHaveValue("3 days");

    // Refused for a field that shows no error: said before the new trip is here.
    await elsewhere(page, "PATCH", address, {
      tripType: "one_way",
      minStayDays: null,
      maxStayDays: null,
      returnWeekdays: [],
    });
    const back = page.getByRole("group", { name: en.filters.backOn });
    await back.locator("label").first().click();
    const late = await lateRead(page, address);
    await save.click();
    const generic = page.getByText(problems.generic, { exact: true });
    await generic.waitFor();
    await expect(refused).toHaveCount(0);
    await answer(page, late, address);
    await refused.waitFor();
    await expect(generic).toHaveCount(0);
  });
});
