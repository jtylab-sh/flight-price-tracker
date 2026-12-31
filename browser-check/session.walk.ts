import type { Page, Route } from "@playwright/test";
import { fillTrip, PASSWORD, signIn, SIGNED_OUT, test } from "./guests.ts";
import { arrive, comeBack, hold, navigate, pressSignOut } from "./hands.ts";
import { tell } from "./kept.ts";
import { test as slowTest } from "./line.ts";
import { addTrip, answer, button } from "./saves.ts";
import { en, expect } from "./watch.ts";

const { auth } = en;

const options = {
  storageState: SIGNED_OUT,
  // Sessions that end while their page is open, someone else's trip, a server
  // that fails once, and the answer to a sign-out that gets lost.
  expected: [
    /^(401 (GET|PATCH)|404 GET|503 GET|no answer POST \/api\/auth\/logout)/,
  ],
};
test.use(options);
slowTest.use(options);

async function signOut(page: Page) {
  await pressSignOut(page);
  await arrive(page, "/sign-in", auth.signInTitle);
}

const says = (page: Page, username: string) =>
  page.getByRole("heading", {
    name: auth.signedInAs.replace("{username}", username),
  });

test("a session that ends while a form is filled in", async ({
  page,
  admin,
  baseURL,
}) => {
  const other = await admin.guest(page);
  const username = await admin.guest(page);
  const id = await addTrip(page, "Holiday");
  const name = page.getByLabel(en.tripForm.name, { exact: true });

  // A link opened signed out leads to its page once signed in, also one put
  // together with a slash too many.
  await page.context().clearCookies();
  await page.goto(`${baseURL}//trips/${id}/edit`);
  await arrive(page, "/sign-in", auth.signInTitle);
  await signIn(page, username);
  await arrive(page, `/trips/${id}/edit`, en.tripForm.editTitle);

  // The same person finds the form as it was, on fresh data, and saves it.
  await name.fill("Half typed");
  await page.context().clearCookies();
  await button(page, en.tripForm.save).click();
  await page.getByText(auth.sessionEnded).waitFor();
  await expect(name).toBeHidden();
  const read = page.waitForResponse(
    (response) => response.ok() && response.url().endsWith(`/api/trips/${id}`),
  );
  await signIn(page, username);
  await read;
  await expect(name).toHaveValue("Half typed");
  await expect(page.locator("main")).toBeFocused();
  await button(page, en.tripForm.save).click();
  await arrive(page, `/trips/${id}`, "Half typed");

  // Someone else finds nothing of it.
  await page.goto(`/trips/${id}/edit`);
  await name.fill("Not for others");
  await page.context().clearCookies();
  await button(page, en.tripForm.save).click();
  await page.getByText(auth.sessionEnded).waitFor();
  await signIn(page, other);
  await arrive(page, "/trips", en.trips.title);
  await page.getByText(en.trips.emptyTitle).waitFor();
  await expect(name).toHaveCount(0);
});

test("a save answered after the session ended", async ({ page, admin }) => {
  const username = await admin.guest(page);
  const id = await addTrip(page, "Before");
  const address = `/api/trips/${id}`;
  let arrived = () => {};
  const saved = new Promise<void>((resolve) => (arrived = resolve));
  let release = () => {};
  const late = new Promise<void>((resolve) => (release = resolve));
  await page.route(`**${address}`, async (route) => {
    if (route.request().method() !== "PATCH") return route.fallback();
    const response = await route.fetch();
    arrived();
    await late;
    await route.fulfill({ response });
  });
  await page.clock.install();
  await page.goto(`/trips/${id}/edit`);
  await page.getByLabel(en.tripForm.name, { exact: true }).fill("After");
  // Old enough to be read again, and before the save, which has a time limit.
  await page.clock.runFor("00:31");
  await button(page, en.tripForm.save).click();
  await saved;
  await page.context().clearCookies();
  await comeBack(page);
  await page.getByText(auth.sessionEnded).waitFor();

  // Sign-in stays, and leads on to where the save would have.
  await answer(page, { release }, address);
  await expect(page).toHaveURL(/\/edit$/);
  await page.getByText(auth.sessionEnded).waitFor();
  await signIn(page, username);
  await arrive(page, `/trips/${id}`, "After");
});

test("another account signs in in another tab", async ({ page, admin }) => {
  const other = await admin.guest(page);
  const theirs = await addTrip(page, "Theirs");
  const username = await admin.guest(page);
  const id = await addTrip(page, "Mine");

  // A save whose answer comes only when the next person is here.
  let arrived = () => {};
  const late = new Promise<void>((resolve) => (arrived = resolve));
  await page.route(`**/api/trips/${id}`, async (route) => {
    if (route.request().method() !== "PATCH") return route.fallback();
    const response = await route.fetch();
    await late;
    await route.fulfill({ response }).catch(() => {});
  });
  await page.goto(`/trips/${id}/edit`);
  await page.getByLabel(en.tripForm.name, { exact: true }).fill("My secret");
  const sent = page.waitForRequest((request) => request.method() === "PATCH");
  await button(page, en.tripForm.save).click();
  await sent;

  const tab = await page.context().newPage();
  await tab.goto("/settings");
  await signOut(tab);
  await arrive(page, "/sign-in", auth.signInTitle);
  await page.getByText(auth.signedOutElsewhere).waitFor();
  await signIn(tab, other);
  await arrive(tab, "/trips", en.trips.title);
  await says(page, other).waitFor();
  arrived();
  await page.getByRole("link", { name: en.errors.backToTrips }).click();
  await page.getByRole("link", { name: "Theirs" }).waitFor();
  await expect(page.getByText("My secret")).toHaveCount(0);

  // A change of account that no tab tells about: the server refuses the page.
  await page.goto(`/trips/${theirs}/edit`);
  const name = page.getByLabel(en.tripForm.name, { exact: true });
  await name.fill("Whose?");
  const login = { username, password: PASSWORD };
  await page.request.post("/api/auth/login", { data: login });
  await button(page, en.tripForm.save).click();
  await page.getByText(auth.sessionEnded).waitFor();
  // Another tab brings the page back to its own person.
  await tab.goto("/settings");
  await pressSignOut(tab);
  await arrive(page, "/sign-in", auth.signInTitle);
  await page.getByText(auth.signedOutElsewhere).waitFor();
  await expect(name).toHaveCount(0);
  await signIn(page, other);
  await arrive(page, "/trips", en.trips.title);
  await navigate(page, en, "settings");
});

// What a tab reads before it knows who is signed in may be the last person's.
// The request left with their cookie: a late answer names them, and one to a
// request that was late itself names nobody, as the session had ended.
for (const [path, late] of [
  ["/trips", "answer"],
  ["/trips", "request"],
  ["/", "request"],
] as const)
  slowTest(
    `another person signs in while ${path} loads, the ${late} late`,
    async ({ page, admin, line }) => {
      const other = await admin.guest(page);
      await admin.guest(page);
      await addTrip(page, "Not for others");
      const tab = await page.context().newPage();
      await tab.goto("/settings");
      // It has asked the same question by now.
      await arrive(tab, "/settings", en.settings.title);

      const status = line.hold("/api/auth/status", late);
      const read = page.waitForResponse("**/api/trips");
      await page.goto(path, { waitUntil: "commit" });
      await status.asked;
      await (await read).finished();
      await signOut(tab);
      await signIn(tab, other);
      await arrive(tab, "/trips", en.trips.title);
      status.release();
      await says(page, other).waitFor();
      await page.getByRole("link", { name: en.errors.backToTrips }).click();
      await page.getByText(en.trips.emptyTitle).waitFor();
    },
  );

slowTest(
  "a session that ends while a tab loads",
  async ({ page, admin, line }) => {
    const other = await admin.guest(page);
    await admin.guest(page);
    await addTrip(page, "Not for others");
    const status = line.hold("/api/auth/status", "request");
    const read = page.waitForResponse("**/api/trips");
    await page.goto("/trips", { waitUntil: "commit" });
    await status.asked;
    await (await read).finished();
    // No tab tells of it.
    await page.request.post("/api/auth/logout");
    status.release();
    await arrive(page, "/sign-in", auth.signInTitle);
    await signIn(page, other);
    await arrive(page, "/trips", en.trips.title);
    // Also not until the list is read again.
    await expect(page.getByText("Not for others")).toHaveCount(0, {
      timeout: 1,
    });
    await page.getByText(en.trips.emptyTitle).waitFor();
  },
);

for (const isTold of [false, true])
  slowTest(
    `the same person signs in elsewhere while a link loads, the sign-out ${isTold ? "told" : "not told"}`,
    async ({ page, admin, line }) => {
      const username = await admin.guest(page);
      const id = await addTrip(page, "Holiday");
      const tab = await page.context().newPage();
      await tab.goto("/settings");
      await arrive(tab, "/settings", en.settings.title);
      const status = line.hold("/api/auth/status", "request");
      await page.goto(`/trips/${id}`, { waitUntil: "commit" });
      await status.asked;
      if (isTold) {
        await signOut(tab);
        await arrive(page, "/sign-in", auth.signInTitle);
      } else {
        await page.request.post("/api/auth/logout");
        await tab.goto("/sign-in");
      }
      await signIn(tab, username);
      await arrive(page, `/trips/${id}`, "Holiday");
    },
  );

for (const left of ["once loaded", "before it loads", "and kept"])
  slowTest(
    `the next person goes back to a link that started over, left ${left}`,
    async ({ page, admin, line }) => {
      const other = await admin.guest(page);
      const username = await admin.guest(page);
      const id = await addTrip(page, "Not for others");
      const trip = `/trips/${id}`;
      const tab = await page.context().newPage();
      const status = line.hold("/api/auth/status", "request");
      await page.goto(trip, { waitUntil: "commit" });
      await status.asked;
      await page.request.post("/api/auth/logout");
      await tab.goto("/sign-in");

      if (left === "once loaded") {
        await signIn(tab, username);
        await arrive(page, trip, "Not for others");
        await navigate(page, en, "settings");
        await signOut(page);
        await page.goBack();
      } else if (left === "before it loads") {
        const code = await hold(page, /\/assets\/.*\.js$/);
        await signIn(tab, username);
        await code.asked;
        await page.goto("about:blank");
        code.release();
        await page.request.post("/api/auth/logout");
        await page.goBack();
      } else {
        // An empty answer leaves the page as it is, like one that the browser
        // kept before the new one came.
        const again = new Promise<void>((resolve) => {
          const empty = async (route: Route) => {
            await route.fulfill({ status: 204 });
            resolve();
          };
          void page.route(`**${trip}`, empty, { times: 1 });
        });
        await signIn(tab, username);
        await again;
        await tell(page, "pagehide");
        await page.request.post("/api/auth/logout");
        await tell(page, "pageshow");
      }
      await arrive(page, "/sign-in", auth.signInTitle);
      await signIn(page, other);
      await arrive(page, "/trips", en.trips.title);
      await page.getByText(en.trips.emptyTitle).waitFor();
    },
  );

test("another person by the time a page asks again who is signed in", async ({
  page,
  admin,
}) => {
  const other = await admin.guest(page);
  await admin.guest(page);
  await addTrip(page, "Not for others");
  const read = page.waitForResponse("**/api/trips");
  await page.route("**/api/auth/status", async (route) => {
    // No tab tells of the change.
    await (await read).finished();
    const login = { username: other, password: PASSWORD };
    await page.request.post("/api/auth/login", { data: login });
    await route.fulfill({ status: 503 });
    await page.unroute("**/api/auth/status");
  });
  await page.goto("/trips", { waitUntil: "commit" });
  expect(await (await read).text()).toContain("Not for others");
  await arrive(page, "/trips", en.trips.title);
  await page.getByText(en.trips.emptyTitle).waitFor();
});

test("signing out while a save and a part of Settings are late", async ({
  page,
  admin,
}) => {
  const other = await admin.guest(page);
  await admin.guest(page);
  let answer = () => {};
  const late = new Promise<void>((resolve) => (answer = resolve));
  const held = async (route: Route) => {
    const response = await route.fetch();
    await late;
    await route.fulfill({ response }).catch(() => {});
  };
  await page.route("**/api/trips", (route) =>
    route.request().method() === "POST" ? held(route) : route.fallback(),
  );
  await fillTrip(page, "Not for others");
  const sent = page.waitForRequest((request) => request.method() === "POST");
  await button(page, en.tripForm.save).click();
  await sent;

  // The passkeys' code comes while the sign-out runs: it asks for nothing.
  const code = await hold(page, /\/assets\/PasskeysSection.*\.js$/);
  await page.route("**/api/auth/logout", async (route) => {
    const response = await route.fetch();
    code.release();
    await page.getByRole("heading", { name: en.passkeys.title }).waitFor();
    await route.fulfill({ response });
  });
  const asked: string[] = [];
  page.on("request", (request) => {
    if (request.url().endsWith("/api/me/passkeys")) asked.push(request.url());
  });
  await navigate(page, en, "settings");
  await button(page, auth.signOut).click();
  await arrive(page, "/sign-in", auth.signInTitle);
  expect(asked).toEqual([]);

  await signIn(page, other);
  await arrive(page, "/trips", en.trips.title);
  answer();
  await page.getByText(en.trips.emptyTitle).waitFor();
  await navigate(page, en, "settings");
  await navigate(page, en, "trips");
  await page.getByText(en.trips.emptyTitle).waitFor();
});

test("the same person after a sign-out whose answer got lost", async ({
  page,
  admin,
}) => {
  const username = await admin.guest(page);
  await page.goto("/settings");
  await page.route("**/api/auth/logout", async (route) => {
    await route.fetch();
    await route.abort();
  });
  await pressSignOut(page);
  await page.getByText(auth.sessionEnded).waitFor();
  await signIn(page, username);
  await arrive(page, "/settings", en.settings.title);
  await expect(page.getByText(auth.signOutFailed)).toHaveCount(0);
});

test("the next person after a sign-out whose answer got lost", async ({
  page,
  admin,
}) => {
  const other = await admin.guest(page);
  await admin.guest(page);
  await addTrip(page, "Not for others");
  const trip = page.getByRole("link", { name: "Not for others" });
  await page.goto("/trips");
  await trip.waitFor();
  await navigate(page, en, "settings");
  await page.route("**/api/auth/logout", async (route) => {
    await route.fetch();
    await route.abort();
  });
  await pressSignOut(page);
  await page.getByText(auth.sessionEnded).waitFor();
  // What is shown before the next person's own trips have come.
  const trips = await hold(page, "**/api/trips");
  await signIn(page, other);
  await arrive(page, "/trips", en.trips.title);
  await trips.asked;
  await expect(trip).toHaveCount(0);
  trips.release();
  await page.getByText(en.trips.emptyTitle).waitFor();
});

test("the next person goes back in the same tab", async ({ page, admin }) => {
  const other = await admin.guest(page);
  await admin.guest(page);
  const id = await addTrip(page, "Not for others");
  const trip = `/trips/${id}`;

  // To a page the last person had open: it is not where the next one starts.
  await page.goto("/trips");
  await page.getByRole("link", { name: "Not for others" }).click();
  await arrive(page, trip, "Not for others");
  await navigate(page, en, "settings");
  await signOut(page);
  await page.goBack();
  await arrive(page, "/sign-in", auth.signInTitle);
  await signIn(page, other);
  await arrive(page, "/trips", en.trips.title);
  await page.getByText(en.trips.emptyTitle).waitFor();
});

test("the next person goes back past another site", async ({
  admin,
  browser,
  baseURL,
}) => {
  // The walks' answers for the map switch the browser's cache off, and this
  // is about that cache: no answers here, and a proxy that leads nowhere
  // keeps the page off the internet.
  const context = await browser.newContext({
    baseURL: baseURL!,
    proxy: { server: "http://127.0.0.1:9", bypass: "localhost,127.0.0.1" },
  });
  const page = await context.newPage();
  const other = await admin.guest(page);
  await admin.guest(page);
  const id = await addTrip(page, "Not for others");
  const trip = `/trips/${id}`;

  await page.goto(trip);
  await arrive(page, trip, "Not for others");
  // The browser keeps none of it: a tab it restores later shows what it kept
  // without asking the server, which no walk can do.
  const kept = await page.evaluate(
    async (addresses) => {
      const found = addresses.map((address) =>
        fetch(address, { cache: "only-if-cached", mode: "same-origin" }).then(
          (answer) => (answer.ok ? [address] : []),
          () => [],
        ),
      );
      return (await Promise.all(found)).flat();
    },
    ["/api/auth/status", "/api/trips", `/api${trip}`, "/api/server"],
  );
  expect(kept).toEqual([]);

  // Back opens the trip anew.
  await page.goto("about:blank");
  await page.goto("/settings");
  await signOut(page);
  await signIn(page, other);
  await arrive(page, "/trips", en.trips.title);
  await page.reload();
  await page.getByText(en.trips.emptyTitle).waitFor();
  while (!page.url().endsWith(trip)) await page.goBack();
  // The first thing shown: a later read would put a stranger's trip right.
  const title = page.getByRole("heading", { level: 1 });
  expect(await title.innerText()).toBe(en.trip.notFoundTitle);
  await context.close();
});
