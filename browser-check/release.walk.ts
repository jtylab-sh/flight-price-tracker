import type { Page } from "@playwright/test";
import { arrive, typeSlowly } from "./hands.ts";
import { en, expect, test } from "./watch.ts";

const GONE = /\/assets\/(ExplorePage|SettingsPage).*\.js$/;

// What a release takes away. A preload that fails is only a warning.
test.use({
  expected: [/ GET \/assets\/|route failed/],
});

/** Counts the times the page is loaded in full. */
function countLoads(page: Page) {
  const loads = { count: 0 };
  page.on("request", (request) => {
    if (request.isNavigationRequest()) loads.count++;
  });
  return loads;
}

test("a tab left open across a release", async ({ page }) => {
  await page.goto("/trips/new");
  const name = page.getByLabel(en.tripForm.name, { exact: true });
  await name.click();
  await typeSlowly(page, "Azores");

  // The new release has other files: the server no longer has these.
  await page.route(GONE, (route) => route.fulfill({ status: 404 }));
  const explore = page.locator('nav a[href="/explore"]');
  await Promise.all([page.waitForRequest(GONE), explore.hover()]);
  // Pointing at a link loads nothing in full: what was typed stays.
  await typeSlowly(page, " in June");
  await expect(name).toHaveValue("Azores in June");

  // Going there does, once, and the new release's page opens.
  const loads = countLoads(page);
  page.once("framenavigated", () => void page.unroute(GONE));
  await explore.click();
  await arrive(page, "/explore", en.explore.title);
  expect(loads.count).toBe(1);

  // A file that stays missing: loaded in full once, then the error page.
  await page.route(GONE, (route) => route.fulfill({ status: 404 }));
  await page.locator('nav a[href="/settings"]').click();
  const reload = page.getByRole("button", { name: en.errors.reload });
  await reload.waitFor();
  expect(loads.count).toBe(2);
  await page.unroute(GONE);
  await reload.click();
  await arrive(page, "/settings", en.settings.title);
});
