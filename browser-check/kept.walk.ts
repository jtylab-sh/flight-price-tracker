import type { Page } from "@playwright/test";
import { SIGNED_OUT } from "./guests.ts";
import { arrive, hold } from "./hands.ts";
import { test } from "./line.ts";
import { addTrip, button, lateRead } from "./saves.ts";
import { en, expect } from "./watch.ts";

// A page the browser keeps whole while another site is open. The browsers of
// the walks keep none, so these tell the page what a browser that does would.
const tell = (page: Page, event: "pagehide" | "pageshow") =>
  page.evaluate((name) => {
    dispatchEvent(new PageTransitionEvent(name, { persisted: true }));
  }, event);

const STATUS = "/api/auth/status";
const { auth, errors } = en;

test.use({
  storageState: SIGNED_OUT,
  // Sessions that end meanwhile, and a server that is away.
  expected: [/^(401 GET|no answer GET)/],
});

/**
 * A modal dialog fills the screen, and its tab says nothing of the trip. What
 * is under one is out of reach for keyboard and screen reader.
 */
async function isCovered(page: Page) {
  const cover = page.locator("dialog:modal");
  await expect(cover).toBeVisible();
  expect(await cover.boundingBox()).toEqual({
    x: 0,
    y: 0,
    ...page.viewportSize(),
  });
  await expect(page).toHaveTitle(en.app.name);
}

/**
 * Firefox drops what a page posts to itself once it is left, and React plans
 * its work that way.
 */
const dropMessages = (page: Page) =>
  page.addInitScript(() => {
    let isAway = false;
    addEventListener("pagehide", () => (isAway = true));
    addEventListener("pageshow", () => (isAway = false));
    const post = Reflect.get(MessagePort.prototype, "postMessage") as (
      message: unknown,
    ) => void;
    MessagePort.prototype.postMessage = function (message: unknown) {
      if (!isAway) post.call(this, message);
    };
  });

test("a kept page that is left again before the answer", async ({
  page,
  admin,
  line,
}) => {
  await admin.guest(page);
  const id = await addTrip(page, "Secret");
  await page.goto(`/trips/${id}`);
  await arrive(page, `/trips/${id}`, "Secret");

  await tell(page, "pagehide");
  const first = line.hold(STATUS, "answer");
  await tell(page, "pageshow");
  await first.asked;
  await tell(page, "pagehide");
  await page.request.post("/api/auth/logout");
  const second = line.hold(STATUS, "answer");
  await tell(page, "pageshow");
  await second.asked;

  // The first answer still names the page's person.
  const answered = page.waitForResponse(`**${STATUS}`);
  first.release();
  await (await answered).finished();
  await page.waitForTimeout(500);
  await isCovered(page);
  second.release();
  await arrive(page, `/trips/${id}`, auth.signInTitle);
  await page.getByText(auth.sessionEnded).waitFor();
});

test("a kept page while the server is away", async ({ page, admin }) => {
  await admin.guest(page);
  const id = await addTrip(page, "Secret");
  await page.goto(`/trips/${id}/edit`);
  const name = page.getByLabel(en.tripForm.name, { exact: true });
  await name.fill("Secret, half typed");

  await page.route(`**${STATUS}`, (route) => route.abort());
  await tell(page, "pagehide");
  await isCovered(page);
  await tell(page, "pageshow");
  const cover = page.getByRole("dialog");
  await expect(cover.getByRole("status")).toHaveText(errors.unreachable);
  await isCovered(page);
  // Tried in vain, and Escape opens nothing.
  const retry = button(page, errors.retry);
  await page.keyboard.press("Tab");
  await expect(retry).toBeFocused();
  await Promise.all([
    page.waitForEvent("requestfailed"),
    page.keyboard.press("Enter"),
  ]);
  await page.keyboard.press("Escape");
  await page.keyboard.press("Escape");
  await isCovered(page);

  // The server is back: the form is as it was, and has the focus.
  await page.unroute(`**${STATUS}`);
  await page.keyboard.press("Enter");
  await expect(cover).toBeHidden();
  await expect(name).toHaveValue("Secret, half typed");
  await expect(name).toBeFocused();
  await expect(page).toHaveTitle(`${en.tripForm.editTitle} · ${en.app.name}`);

  // Back online, the page asks by itself.
  await page.route(`**${STATUS}`, (route) => route.abort());
  await tell(page, "pagehide");
  await tell(page, "pageshow");
  await retry.waitFor();
  await page.unroute(`**${STATUS}`);
  await page.evaluate(() => dispatchEvent(new Event("online")));
  await expect(name).toBeFocused();
});

test("a session that ends after a half filled field is left", async ({
  page,
  admin,
}) => {
  await dropMessages(page);
  await admin.guest(page);
  const id = await addTrip(page, "Secret");
  await page.goto(`/trips/${id}/edit`);
  const name = page.getByLabel(en.tripForm.name, { exact: true });
  // Without the mouse: a real browser moves it only once the page is back.
  await name.fill("half typed");
  await page.waitForLoadState("networkidle");

  await tell(page, "pagehide");
  await page.request.post("/api/auth/logout");
  await tell(page, "pageshow");
  await arrive(page, `/trips/${id}/edit`, auth.signInTitle);
  await expect(name).toBeHidden();
});

test("a kept page that is left again after the server was away", async ({
  page,
  admin,
}) => {
  await dropMessages(page);
  await admin.guest(page);
  const id = await addTrip(page, "Secret");
  await page.goto(`/trips/${id}`);
  await arrive(page, `/trips/${id}`, "Secret");
  await page.route(`**${STATUS}`, (route) => route.abort());
  await tell(page, "pagehide");
  await tell(page, "pageshow");
  const retry = button(page, errors.retry);
  await retry.waitFor();
  await page.unroute(`**${STATUS}`);
  await retry.click();
  await expect(retry).toBeHidden();
  await arrive(page, `/trips/${id}`, "Secret");

  await tell(page, "pagehide");
  await page.request.post("/api/auth/logout");
  await tell(page, "pageshow");
  await arrive(page, `/trips/${id}`, auth.signInTitle);
});

test("a kept page that asks twice", async ({ page, admin, line }) => {
  await admin.guest(page);
  const id = await addTrip(page, "Secret");
  await page.goto(`/trips/${id}`);
  await arrive(page, `/trips/${id}`, "Secret");

  await tell(page, "pagehide");
  const first = line.hold(STATUS, "answer");
  await tell(page, "pageshow");
  await first.asked;
  await page.request.post("/api/auth/logout");
  const second = line.hold(STATUS, "answer");
  await page.evaluate(() => dispatchEvent(new Event("focus")));
  await second.asked;

  // The first answer still names the page's person.
  const answered = page.waitForResponse(`**${STATUS}`);
  first.release();
  await (await answered).finished();
  await page.waitForTimeout(500);
  await isCovered(page);
  second.release();
  await arrive(page, `/trips/${id}`, auth.signInTitle);
});

test("a trip that arrives while its page is covered", async ({
  page,
  admin,
  line,
}) => {
  await admin.guest(page);
  const id = await addTrip(page, "Secret");
  const trip = await lateRead(page, `/api/trips/${id}`);
  const known = page.waitForResponse(`**${STATUS}`);
  await page.goto(`/trips/${id}`, { waitUntil: "commit" });
  await trip.asked;
  await (await known).finished();
  // Left before it has taken that in, the page would start over.
  await page.waitForTimeout(500);

  await tell(page, "pagehide");
  const status = line.hold(STATUS, "answer");
  await tell(page, "pageshow");
  await status.asked;
  trip.release();
  await page.getByText("Secret", { exact: true }).first().waitFor();
  await page.waitForTimeout(500);
  await isCovered(page);
  status.release();
  await expect(page).toHaveTitle(`Secret · ${en.app.name}`);
  await expect(page.locator("dialog:modal")).toHaveCount(0);
});

test("a page that is left before it is drawn", async ({ page, admin }) => {
  await admin.guest(page);
  const id = await addTrip(page, "Secret");
  const words = await hold(page, /\/assets\/en-.*\.js$/);
  const reads = [STATUS, `/api/trips/${id}`].map((address) =>
    page.waitForResponse(`**${address}`),
  );
  await page.goto(`/trips/${id}`, { waitUntil: "commit" });
  await words.asked;
  for (const read of reads) await (await read).finished();

  await tell(page, "pagehide");
  await page.request.post("/api/auth/logout");
  await tell(page, "pageshow");
  await isCovered(page);
  words.release();
  await arrive(page, `/trips/${id}`, auth.signInTitle);
});
