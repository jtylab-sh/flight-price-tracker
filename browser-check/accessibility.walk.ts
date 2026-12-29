import { MADEIRA } from "../scripts/demo.ts";
import { arrive } from "./hands.ts";
import { en, expect, test } from "./watch.ts";

test("a dialog says what it asks", async ({ page }) => {
  await page.goto("/trips");
  await page.getByRole("link", { name: MADEIRA.name, exact: true }).click();
  await arrive(page, /^\/trips\/\d+$/, MADEIRA.name);
  await page.getByRole("button", { name: en.trip.delete, exact: true }).click();

  const dialog = page.getByRole("alertdialog", { name: en.trip.deleteTitle });
  await expect.soft(dialog).toHaveAccessibleDescription(en.trip.deleteBody);
  await page.keyboard.press("Escape");
  await dialog.waitFor({ state: "hidden" });
});
