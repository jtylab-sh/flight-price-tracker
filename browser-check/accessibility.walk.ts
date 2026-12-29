import type { Locator, Page } from "@playwright/test";
import { MADEIRA } from "../scripts/demo.ts";
import { arrive } from "./hands.ts";
import { en, expect, test } from "./watch.ts";

const form = en.tripForm;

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

test("high contrast shows what is ticked, chosen and typed in", async ({
  page,
}) => {
  await page.emulateMedia({ forcedColors: "active" });
  await page.goto("/trips/new");
  await arrive(page, "/trips/new", form.addTitle);

  const oneWay = page.locator("label", { hasText: form.types.one_way });
  await changes(page, "a chosen radio", oneWay, () => oneWay.click());

  await page.locator("summary", { hasText: en.filters.title }).click();
  const weekday = page
    .getByRole("group", { name: en.filters.leaveOn })
    .locator("label")
    .first();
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
  const openNextMonth = async () => {
    await window.getByRole("button", { name: form.openCalendar }).click();
    await calendar.getByRole("button", { name: form.nextMonth }).click();
  };
  await openNextMonth();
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
