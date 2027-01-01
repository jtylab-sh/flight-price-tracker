import type { Page } from "@playwright/test";
import { PASSWORD, signIn, SIGNED_OUT } from "./guests.ts";
import { arrive, hold } from "./hands.ts";
import { dropMessages, isCovered, tell } from "./kept.ts";
import { test } from "./line.ts";
import { addTrip, button, lateRead } from "./saves.ts";
import { en, expect } from "./watch.ts";

// Pages that the browser keeps whole (`kept.ts`) and brings back.
const STATUS = "/api/auth/status";
const SIGN_IN = /\/assets\/SignInPage-.*\.js$/;
const { auth, errors } = en;

/** Waits until the app runs: the words are asked for before it does. */
const runs = (page: Page) =>
  page.locator("dialog").waitFor({ state: "attached" });

test.use({
  storageState: SIGNED_OUT,
  // Sessions that end meanwhile, a server that is away, words that do not
  // come, and code still on its way as a page is loaded anew (Firefox).
  expected: [
    /^(401 (GET|PATCH)|no answer GET|console error .*(catalog load failed|\/SignInPage-))/,
  ],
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
  const username = await admin.guest(page);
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

  // Left at sign-in, it still waits behind it.
  await tell(page, "pagehide");
  await tell(page, "pageshow");
  await signIn(page, username);
  await expect(name).toHaveValue("half typed");
});

/**
 * A half filled form whose session ends, left while the code of sign-in
 * loads. The clock stands still: the page waits only as long as a walk says.
 */
async function leaveBeforeSignIn(page: Page) {
  await page.clock.install();
  const id = await addTrip(page, "Secret");
  await page.goto(`/trips/${id}/edit`);
  const name = page.getByLabel(en.tripForm.name, { exact: true });
  await name.fill("half typed");
  const code = await hold(page, SIGN_IN);
  await page.request.post("/api/auth/logout");
  await button(page, en.tripForm.save).click();
  await code.asked;
  await page.locator("[aria-busy=true]").waitFor();
  await page.clock.pauseAt(Date.now() + 60_000);
  await tell(page, "pagehide");
  await isCovered(page);
  return { path: `/trips/${id}/edit`, name, code };
}

/** Lets the clock go on, little by little, until `is` holds. */
const goOnUntil = (page: Page, is: () => Promise<boolean>) =>
  expect
    .poll(async () => {
      await page.clock.runFor(10);
      return is();
    })
    .toBe(true);

for (const who of ["the same", "another"])
  test(`${who} person after a page is left while its sign-in loads`, async ({
    page,
    admin,
  }) => {
    const other = await admin.guest(page);
    const username = await admin.guest(page);
    const { path, name, code } = await leaveBeforeSignIn(page);
    if (who === "another") {
      const login = { username: other, password: PASSWORD };
      await page.request.post("/api/auth/login", { data: login });
    }

    // Left once more: the page waits anew each time it is back.
    await tell(page, "pageshow");
    await page.clock.runFor("00:04");
    await tell(page, "pagehide");
    await tell(page, "pageshow");
    await page.clock.runFor("00:02");
    await isCovered(page);
    code.release();
    const title = page.getByRole("heading", { name: auth.signInTitle });
    await goOnUntil(page, () => title.isVisible());

    // With sign-in there, the page waits for as long as it takes.
    await page.clock.runFor("00:06");
    await page.clock.resume();
    await arrive(page, path, auth.signInTitle);
    await expect(name).toBeHidden();
    if (who === "another") {
      await signIn(page, other);
      await arrive(page, "/trips", en.trips.title);
      await page.getByText(en.trips.emptyTitle).waitFor();
      await expect(name).toHaveCount(0);
    } else {
      await signIn(page, username);
      await expect(name).toHaveValue("half typed");
    }
  });

test("the same person signs in elsewhere while a page waits for its sign-in", async ({
  page,
  admin,
}) => {
  const username = await admin.guest(page);
  const { name } = await leaveBeforeSignIn(page);
  await tell(page, "pageshow");
  const login = { username, password: PASSWORD };
  const answer = await page.request.post("/api/auth/login", { data: login });
  // What the other tab tells.
  await page.evaluate(
    (user) => {
      new BroadcastChannel("session").postMessage(user);
    },
    await answer.json(),
  );
  const outline = page.locator("[aria-busy=true]");
  await goOnUntil(page, async () => (await outline.count()) === 0);
  await isCovered(page);
  await page.clock.runFor("00:06");
  await page.clock.resume();
  await expect(page.locator("dialog:modal")).toHaveCount(0);
  await expect(name).toHaveValue("half typed");
});

test("a page that is left and whose sign-in never comes", async ({
  page,
  admin,
  line,
}) => {
  await admin.guest(page);
  const id = await addTrip(page, "Secret");
  await page.goto(`/trips/${id}`);
  await arrive(page, `/trips/${id}`, "Secret");
  await page.route(SIGN_IN, () => {}, { times: 1 });

  // The session ends after the answer that names the page's person: what the
  // page then reads again is refused.
  await tell(page, "pagehide");
  const status = line.hold(STATUS, "answer");
  await tell(page, "pageshow");
  await status.asked;
  await page.request.post("/api/auth/logout");
  status.release();
  await page.locator("[aria-busy=true]").waitFor();

  // The page waits a while, then is loaded anew.
  await tell(page, "pagehide");
  await tell(page, "pageshow");
  await arrive(page, "/sign-in", auth.signInTitle);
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
  const reads = [`/api/trips/${id}`, "/api/server"].map((address) =>
    page.waitForResponse(`**${address}`),
  );
  await retry.click();
  await expect(retry).toBeHidden();
  await arrive(page, `/trips/${id}`, "Secret");
  // Refused while the page is away they would end its session there and then,
  // and React would wait for a dropped message. A real browser holds them back.
  for (const read of reads) await (await read).finished();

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
  await runs(page);
  for (const read of reads) await (await read).finished();

  await tell(page, "pagehide");
  await page.request.post("/api/auth/logout");
  await tell(page, "pageshow");
  await isCovered(page);
  words.release();
  await arrive(page, `/trips/${id}`, auth.signInTitle);
});

for (const when of ["before it is left", "once it is back"])
  test(`a kept page whose words fail to come ${when}`, async ({
    page,
    admin,
  }) => {
    await admin.guest(page);
    const id = await addTrip(page, "Secret");
    const file = /\/assets\/en-.*\.js$/;
    // However often they are asked for, until the page is loaded anew.
    let loads = 0;
    page.on("request", (request) => {
      if (request.isNavigationRequest()) loads++;
    });
    await page.route(file, (route) =>
      loads > 1 ? route.continue() : route.abort(),
    );
    const words = await hold(page, file);
    const known = page.waitForResponse(`**${STATUS}`);
    await page.goto(`/trips/${id}`, { waitUntil: "commit" });
    await words.asked;
    await runs(page);
    await (await known).finished();
    if (when === "before it is left") {
      words.release();
      await page.getByRole("alert").waitFor();
    }

    await tell(page, "pagehide");
    await isCovered(page);
    await page.request.post("/api/auth/logout");
    await tell(page, "pageshow");
    words.release();
    await arrive(page, "/sign-in", auth.signInTitle);
  });
