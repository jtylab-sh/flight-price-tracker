import type { Page } from "@playwright/test";
import { fillTrip, PASSWORD, SIGNED_OUT, test } from "./guests.ts";
import { arrive, choose, comeBack, hold, inPage, navigate } from "./hands.ts";
import { addTrip } from "./saves.ts";
import { en, expect, it } from "./watch.ts";

const { auth, errors, notifications, tripForm } = en;

test.use({
  storageState: SIGNED_OUT,
  // The failures these walks make, and the used invite tried again.
  expected: [/^(403|500|401 POST|no answer) /],
});

const press = (page: Page, name: string) =>
  page.getByRole("button", { name, exact: true }).click();

const tripNames = async (page: Page) => {
  const trips = await (await page.request.get("/api/trips")).json();
  return (trips as { name: string }[]).map(({ name }) => name);
};

test("a refresh that fails, and changes that fail", async ({ page, admin }) => {
  await admin.guest(page);
  const id = await addTrip(page, "Stays");
  await page.clock.install();
  // No globe: it loads its map workers at any time, also just as the line is
  // cut, and says so in the console.
  await page.route(/\/assets\/maplibre/, (route) => route.abort());
  await page.goto("/trips");
  const card = page.getByRole("link", { name: "Stays" });
  await card.waitFor();
  await page.route("**/api/trips", (route) =>
    route.fulfill({ status: 403, json: {} }),
  );
  await page.clock.runFor("00:31");
  await comeBack(page);
  await page.getByText(errors.refreshFailed).waitFor();
  await expect(card).toBeVisible();
  await page.unroute("**/api/trips");
  await press(page, en.trips.retry);
  await page.getByText(errors.refreshFailed).waitFor({ state: "hidden" });

  // Offline too, until the line is back.
  await page.clock.runFor("00:31");
  await page.context().setOffline(true);
  await comeBack(page);
  // The app tries a few times first, a little later each time.
  await expect(async () => {
    await page.clock.runFor("00:02");
    expect(await page.getByText(errors.offline).isVisible()).toBe(true);
  }).toPass();
  await expect(card).toBeVisible();
  await page.context().setOffline(false);
  await page.getByText(errors.refreshFailed).waitFor({ state: "hidden" });

  // The same in Explore, whose results stay too.
  await navigate(page, en, "explore");
  const ranking = page.getByRole("heading", { name: en.explore.ranking });
  await ranking.waitFor();
  await page.route("**/api/{server,explore?*}", (route) =>
    route.fulfill({ status: 403, json: {} }),
  );
  await page.clock.runFor("10:01");
  await comeBack(page);
  await page.getByText(errors.refreshFailed).waitFor();
  await page.getByText(en.explore.refusedTitle).waitFor();
  await expect(ranking).toBeVisible();
  await page.unroute("**/api/{server,explore?*}");

  // Delete fails once its dialog was closed.
  await page.goto(`/trips/${id}`);
  let answer = () => {};
  const closed = new Promise<void>((resolve) => (answer = resolve));
  await page.route(`**/api/trips/${id}`, async (route) => {
    if (route.request().method() !== "DELETE") return route.fallback();
    await closed;
    await route.fulfill({ status: 500, json: {} });
  });
  await press(page, en.trip.delete);
  const dialog = page.getByRole("alertdialog");
  await dialog.getByRole("button", { name: en.trip.deleteConfirm }).click();
  await page.keyboard.press("Escape");
  await dialog.waitFor({ state: "hidden" });
  answer();
  await page.getByText(en.trip.failed.delete).waitFor();

  // Unlike every other call, the two sends may take longer than 25 seconds.
  const data = { urls: ["ntfy://127.0.0.1/walk"] };
  await page.request.put("/api/me/notifications", { data });
  await navigate(page, en, "settings");
  const sends = "**/api/me/notifications/*";
  await page.route(sends, (route) =>
    route.fulfill({ json: { delivered: true, error: null } }),
  );
  for (const [name, sent] of [
    [notifications.test, notifications.testDelivered],
    [notifications.digestNow, notifications.digestDelivered],
  ] as const) {
    const slow = await hold(page, sends);
    await press(page, name);
    await slow.asked;
    await page.clock.runFor("00:26");
    slow.release();
    await inPage(page, sent).waitFor();
  }

  await page.route("**/api/{me,auth/logout}", (route) =>
    route.fulfill({ status: 500, json: {} }),
  );
  await press(page, auth.signOut);
  await page.getByText(auth.signOutFailed).waitFor();
  await choose(page, en.language.label, it.language.it);
  await page.getByText(it.trip.failed.update).waitFor();
});

test("a sign-out that fails while Settings loads", async ({ page, admin }) => {
  await admin.guest(page);
  const code = await hold(page, /\/assets\/PasskeysSection.*\.js$/);
  await page.route("**/api/auth/logout", async (route) => {
    code.release();
    await page.getByRole("heading", { name: en.passkeys.title }).waitFor();
    await route.fulfill({ status: 500, json: {} });
  });
  await page.goto("/settings");
  // The passkeys, not asked for while it ran, are read now.
  const read = page.waitForResponse("**/api/me/passkeys");
  await press(page, auth.signOut);
  await page.getByText(auth.signOutFailed).waitFor();
  await read;
});

test("an invite page whose sign-out fails", async ({ page, admin }) => {
  await admin.guest(page);
  const { token } = await admin.invite();
  await page.route("**/api/auth/logout", (route) =>
    route.fulfill({ status: 500, json: {} }),
  );
  await page.goto(`/invite#${token}`);
  await press(page, auth.signOut);
  await page.getByText(auth.signOutFailed).waitFor();
});

test("offline, and answers that get lost", async ({ page, admin }) => {
  const { token } = await admin.invite();
  /** The server does it, and its answer never comes. */
  const loseAnswer = (address: string) =>
    page.route(
      address,
      async (route) => {
        await route.fetch();
        await route.abort();
      },
      { times: 1 },
    );
  await page.goto(`/invite#${token}`);
  await page.getByLabel(auth.username).fill(admin.newName());
  await page.getByLabel(auth.password, { exact: true }).fill(PASSWORD);
  await page.getByLabel(auth.repeatPassword).fill(PASSWORD);
  await loseAnswer("**/api/auth/accept-invite");
  await press(page, auth.createAccount);
  await page.getByText(auth.problems.generic).waitFor();
  // The account is there, so the second press signs in.
  await press(page, auth.createAccount);
  await arrive(page, "/trips", en.trips.title);

  await fillTrip(page, "Once");
  await loseAnswer("**/api/trips");
  await press(page, tripForm.save);
  await page.getByText(tripForm.problems.generic).waitFor();
  // The trip is there, so the second press opens it.
  await press(page, tripForm.save);
  await arrive(page, /^\/trips\/\d+$/, "Once");
  expect(await tripNames(page)).toEqual(["Once"]);

  // Offline a save fails at once, and does not happen later.
  await page.goto("/trips");
  await page.getByRole("link", { name: "Once", exact: true }).click();
  await arrive(page, /^\/trips\/\d+$/, "Once");
  await page.getByRole("link", { name: en.trip.edit, exact: true }).click();
  await arrive(page, /\/edit$/, tripForm.editTitle);
  await page.getByLabel(tripForm.name, { exact: true }).fill("Given up");
  await page.context().setOffline(true);
  await press(page, tripForm.save);
  await page.getByText(errors.offline).waitFor();
  await page.context().setOffline(false);
  await page.getByText(errors.offline).waitFor({ state: "hidden" });
  await page.getByRole("link", { name: tripForm.cancel }).click();
  await arrive(page, /^\/trips\/\d+$/, "Once");
  // One more reading, so that a save kept for later would have been sent.
  await comeBack(page);
  await navigate(page, en, "trips");
  await page.getByRole("link", { name: "Once", exact: true }).waitFor();
  expect(await tripNames(page)).toEqual(["Once"]);
});
