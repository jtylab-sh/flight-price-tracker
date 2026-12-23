import type { Page } from "@playwright/test";
import { SIGNED_OUT, test } from "./guests.ts";
import { arrive, typeSlowly } from "./hands.ts";
import { en, expect } from "./watch.ts";

const GONE = /\/assets\/(ExplorePage|SettingsPage).*\.js$/;

// What a release takes away. A preload that fails is only a warning.
test.use({
  storageState: SIGNED_OUT,
  expected: [/ GET \/assets\/|route failed/],
});

const link = (page: Page, to: string) => page.locator(`nav a[href="${to}"]`);

/**
 * The new release has other files: the server no longer has these, until the
 * page is loaded in full and asks for the new ones.
 */
async function release(page: Page) {
  const loads = { count: 0 };
  page.on("request", (request) => {
    if (request.isNavigationRequest()) loads.count++;
  });
  await page.route(GONE, (route) =>
    loads.count > 0 ? route.continue() : route.fulfill({ status: 404 }),
  );
  return loads;
}

// Neither walk leaves a page with the globe by a full load: Playwright's
// Firefox logs an error for a map worker stopped while it starts.
test("a tab left open across a release", async ({ page, admin }) => {
  await admin.guest(page);
  await page.goto("/trips/new");
  const name = page.getByLabel(en.tripForm.name, { exact: true });
  await name.click();
  await typeSlowly(page, "Azores");

  const loads = await release(page);
  const settings = link(page, "/settings");
  await Promise.all([page.waitForRequest(GONE), settings.hover()]);
  // Pointing at a link loads nothing in full: what was typed stays.
  await typeSlowly(page, " in June");
  await expect(name).toHaveValue("Azores in June");

  // Going there does, once, and the new release's page opens.
  await settings.click();
  await arrive(page, "/settings", en.settings.title);
  expect(loads.count).toBe(1);

  // A file that stays missing: loaded in full once, then the error page.
  const missing = /\/assets\/ExplorePage.*\.js$/;
  await page.route(missing, (route) => route.fulfill({ status: 404 }));
  await link(page, "/explore").click();
  const reload = page.getByRole("button", { name: en.errors.reload });
  await reload.waitFor();
  expect(loads.count).toBe(2);
  await page.unroute(missing);
  await reload.click();
  await arrive(page, "/explore", en.explore.title);
});

test("a save on its way when the page is loaded in full", async ({
  page,
  admin,
}) => {
  await admin.guest(page);
  await page.goto("/settings");
  const choices = page.getByRole("group", { name: en.notifications.defaults });
  await choices.waitFor();
  const loads = await release(page);
  // A slow line: the save reaches the server after the person has left.
  let send = () => {};
  const sent = new Promise<void>((resolve) => (send = resolve));
  await page.route("**/api/me/notifications", async (route) => {
    if (route.request().method() !== "GET") await sent;
    await route.continue();
  });
  const saved = page.waitForResponse(
    (answer) =>
      answer.request().method() !== "GET" &&
      answer.url().endsWith("/api/me/notifications"),
  );
  await choices.locator("label").first().click();
  await link(page, "/explore").click();
  await page.waitForURL("**/explore");
  // Long enough for a full load that does not wait.
  await page.waitForTimeout(1_000);
  expect(loads.count).toBe(0);
  send();
  await saved;
  await arrive(page, "/explore", en.explore.title);
  expect(loads.count).toBe(1);
});
