import type { Locator } from "@playwright/test";
import { MADEIRA } from "../scripts/demo.ts";
import { arrive } from "./hands.ts";
import { en, expect, test } from "./watch.ts";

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
