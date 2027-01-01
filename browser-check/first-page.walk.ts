import type { Page } from "@playwright/test";
import { FIRST_PAGES } from "../web/src/app/firstPages.ts";
import { PASSWORD, signIn, SIGNED_OUT, test } from "./guests.ts";
import { arrive, hold, pressSignOut } from "./hands.ts";
import { isCovered, tell } from "./kept.ts";
import { test as slowTest } from "./line.ts";
import { addTrip, button, lateRead } from "./saves.ts";
import { en, expect } from "./watch.ts";

// What `index.html` starts before the app's scripts are here.
const { auth, trips, tripForm } = en;
const STATUS = "/api/auth/status";
const TRIPS = "/api/trips";
/** The app's first script: without it nothing of the app runs. */
const ENTRY = /\/assets\/index-[\w-]+\.js$/;

test.use({
  storageState: SIGNED_OUT,
  // Pages opened signed out, and early reads that fail.
  expected: [/^(401 GET|503 GET|no answer GET)/],
});

/** Opens `path` and holds the app's scripts until `release`. */
async function openEarly(page: Page, path: string) {
  const asked: string[] = [];
  page.on("request", (request) => asked.push(new URL(request.url()).pathname));
  const scripts = await hold(page, ENTRY);
  await page.goto(path, { waitUntil: "commit" });
  await scripts.asked;
  return { asked, release: scripts.release };
}

test("a page's reads and files, asked for before the scripts run", async ({
  page,
  admin,
}) => {
  await admin.guest(page);
  const id = String(await addTrip(page, "Holiday"));
  const open = async (
    path: string,
    name: string,
    to: string,
    heading: string,
  ) => {
    const first = FIRST_PAGES.find(({ address }) => path.match(address))!;
    const reads = first.reads.map((read) => read.replace("{id}", id));
    const tab = await page.context().newPage();
    const { asked, release } = await openEarly(tab, path);
    const isAsked = (file: string) =>
      asked.some((one) => one.startsWith(`/assets/${file}-`));
    await expect
      .poll(() => reads.every((read) => asked.includes(read)))
      .toBe(true);
    await expect.poll(() => isAsked(name) && isAsked("en")).toBe(true);
    release();
    await arrive(tab, to, heading);
    // The app takes the answers: it does not ask again.
    for (const read of reads)
      expect(asked.filter((one) => one === read)).toEqual([read]);
    await tab.close();
  };
  await open("/", "TripsPage", "/trips", trips.title);
  await open("/trips/new", "NewTripPage", "/trips/new", tripForm.addTitle);
  await open(`/trips/${id}`, "TripPage", `/trips/${id}`, "Holiday");
  await open(
    `/trips/${id}/edit`,
    "EditTripPage",
    `/trips/${id}/edit`,
    tripForm.editTitle,
  );
  await open("/explore", "ExplorePage", "/explore", en.explore.title);
  await open("/settings", "SettingsPage", "/settings", en.settings.title);

  await page.context().clearCookies();
  await open("/sign-in", "SignInPage", "/sign-in", auth.signInTitle);
  await open(`/trips/${id}`, "TripPage", "/sign-in", auth.signInTitle);
});

test("another person signs in before the scripts run", async ({
  page,
  admin,
}) => {
  const other = await admin.guest(page);
  await admin.guest(page);
  await addTrip(page, "Not for others");
  const tab = await page.context().newPage();
  await tab.goto("/settings");
  await arrive(tab, "/settings", en.settings.title);

  const reads = [STATUS, TRIPS].map((read) =>
    page.waitForResponse(`**${read}`),
  );
  const { release } = await openEarly(page, "/trips");
  for (const read of reads) await (await read).finished();
  await pressSignOut(tab);
  await arrive(tab, "/sign-in", auth.signInTitle);
  await signIn(tab, other);
  await arrive(tab, "/trips", trips.title);
  release();
  await arrive(page, "/trips", trips.title);
  await page.getByText(trips.emptyTitle).waitFor();
});

test("another person by the time a kept page is back", async ({
  page,
  admin,
}) => {
  const other = await admin.guest(page);
  await admin.guest(page);
  await addTrip(page, "Not for others");
  await page.goto("/trips");
  await page.getByRole("link", { name: "Not for others" }).waitFor();
  await tell(page, "pagehide");
  // No tab tells of it.
  const login = { username: other, password: PASSWORD };
  await page.request.post("/api/auth/login", { data: login });
  await isCovered(page);
  await tell(page, "pageshow");
  await arrive(page, "/trips", auth.signInTitle);
  await page.getByText(auth.sessionEnded).waitFor();
});

for (const read of [STATUS, TRIPS])
  for (const how of ["fails", "is refused"])
    test(`an early read of ${read} that ${how}`, async ({ page, admin }) => {
      await admin.guest(page);
      await addTrip(page, "Holiday");
      await page.route(
        `**${read}`,
        (route) =>
          how === "fails" ? route.abort() : route.fulfill({ status: 503 }),
        { times: 1 },
      );
      const over =
        how === "fails"
          ? page.waitForEvent("requestfailed", (request) =>
              request.url().endsWith(read),
            )
          : page.waitForResponse(`**${read}`);
      const { release } = await openEarly(page, "/trips");
      await over;
      release();
      await page.getByRole("link", { name: "Holiday" }).waitFor();
    });

/** Puts the page's time limits on its clock, which the walk moves on. */
async function moveTime(page: Page) {
  await page.clock.install();
  await page.addInitScript(() => {
    AbortSignal.timeout = (ms) => {
      const limit = new AbortController();
      const reason = new DOMException("too late", "TimeoutError");
      setTimeout(() => limit.abort(reason), ms);
      return limit.signal;
    };
  });
}

const timesRead = (asked: string[]) =>
  asked.filter((one) => one === TRIPS).length;

test("an early read that is never answered", async ({ page, admin }) => {
  await admin.guest(page);
  await addTrip(page, "Holiday");
  await moveTime(page);
  await page.route(`**${TRIPS}`, () => {}, { times: 1 });
  const { release } = await openEarly(page, "/trips");
  release();
  await arrive(page, "/trips", trips.title);
  await page.clock.runFor("00:26");
  await button(page, trips.retry).click();
  await page.getByRole("link", { name: "Holiday" }).waitFor();
});

test("scripts that come after more than 25 seconds", async ({
  page,
  admin,
}) => {
  await admin.guest(page);
  await addTrip(page, "Holiday");
  await moveTime(page);
  const reads = [STATUS, TRIPS].map((read) =>
    page.waitForResponse(`**${read}`),
  );
  const { asked, release } = await openEarly(page, "/trips");
  for (const read of reads) await (await read).finished();
  await page.clock.runFor("00:27");
  release();
  await page.getByRole("link", { name: "Holiday" }).waitFor();
  // The early answer is old by now.
  expect(timesRead(asked)).toBe(2);
});

test("scripts that come just before 25 seconds, the trips after", async ({
  page,
  admin,
}) => {
  await admin.guest(page);
  await addTrip(page, "Holiday");
  await moveTime(page);
  const late = await lateRead(page, TRIPS);
  const { asked, release } = await openEarly(page, "/trips");
  await late.asked;
  await page.clock.runFor("00:20");
  release();
  await arrive(page, "/trips", trips.title);
  await page.clock.runFor("00:10");
  late.release();
  await page.getByRole("link", { name: "Holiday" }).waitFor();
  expect(timesRead(asked)).toBe(1);
});

// The browser has six connections to the server when there is no HTTP/2 in
// front, for all its tabs: two first pages can hold them all.
slowTest(
  "two tabs whose early reads all hang",
  async ({ page, admin, line }) => {
    await admin.guest(page);
    const tabs = [page, await page.context().newPage()];
    await page.clock.install();
    line.hang(6);
    const scripts = [];
    for (const tab of tabs) scripts.push(await openEarly(tab, "/trips"));
    await expect.poll(() => line.hanging.size).toBe(6);
    await page.clock.runFor("00:26");
    for (const { release } of scripts) release();
    for (const tab of tabs) await arrive(tab, "/trips", trips.title);
    expect(line.hanging.size).toBe(0);
  },
);
