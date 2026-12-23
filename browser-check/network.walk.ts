import type { Page } from "@playwright/test";
import { MADEIRA } from "../scripts/demo.ts";
import { addTrip, PASSWORD, SIGNED_OUT, test } from "./guests.ts";
import { arrive, choose, comeBack, navigate } from "./hands.ts";
import { en, expect, it } from "./watch.ts";

const { auth, errors, tripForm } = en;

test.use({
  storageState: SIGNED_OUT,
  // The failures these walks make, and the used invite tried again.
  expected: [/^(403|500|401 POST|no answer) /],
});

const press = (page: Page, name: string) =>
  page.getByRole("button", { name, exact: true }).click();

/** Add trip, filled in as Explore does. */
async function filledIn(page: Page, name: string) {
  await page.goto("/trips/new");
  const trip = {
    origins: MADEIRA.origins,
    destinations: MADEIRA.destinations,
    windowStart: MADEIRA.earliestDeparture,
    windowEnd: MADEIRA.latestReturn,
    minDays: MADEIRA.minStayDays,
    maxDays: MADEIRA.maxStayDays,
  };
  await page.evaluate(
    (usr) => history.replaceState({ usr, key: "x", idx: 0 }, ""),
    { cancelTo: "/trips", trip },
  );
  await page.reload();
  await page.getByLabel(tripForm.name, { exact: true }).fill(name);
}

const tripNames = async (page: Page) => {
  const trips = await (await page.request.get("/api/trips")).json();
  return (trips as { name: string }[]).map(({ name }) => name);
};

test("a refresh that fails, and changes that fail", async ({ page, admin }) => {
  await admin.guest(page);
  const id = await addTrip(page.request, "Stays");
  await page.clock.install();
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

  await navigate(page, en, "settings");
  await page.route("**/api/{me,auth/logout}", (route) =>
    route.fulfill({ status: 500, json: {} }),
  );
  await press(page, auth.signOut);
  await page.getByText(auth.signOutFailed).waitFor();
  await choose(page, en.language.label, it.language.it);
  await page.getByText(it.trip.failed.update).waitFor();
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

  await filledIn(page, "Once");
  await loseAnswer("**/api/trips");
  await press(page, tripForm.save);
  await page.getByText(tripForm.problems.unanswered).waitFor();
  expect(await tripNames(page)).toEqual(["Once"]);

  // Offline a save fails at once, and does not happen after Cancel.
  await page.goto("/trips");
  await page.getByRole("link", { name: "Once", exact: true }).click();
  await arrive(page, /^\/trips\/\d+$/, "Once");
  await page.getByRole("link", { name: en.trip.edit, exact: true }).click();
  await arrive(page, /\/edit$/, tripForm.editTitle);
  await page.getByLabel(tripForm.name, { exact: true }).fill("Given up");
  await page.context().setOffline(true);
  await press(page, tripForm.save);
  await page.getByText(errors.offline).waitFor();
  await page.getByRole("link", { name: tripForm.cancel }).click();
  await arrive(page, /^\/trips\/\d+$/, "Once");
  await page.context().setOffline(false);
  // One more reading, so that a save kept for later would have been sent.
  await comeBack(page);
  await navigate(page, en, "trips");
  await page.getByRole("link", { name: "Once", exact: true }).waitFor();
  expect(await tripNames(page)).toEqual(["Once"]);
});
