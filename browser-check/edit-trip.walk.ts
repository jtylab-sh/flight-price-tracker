import type { Page } from "@playwright/test";
import { LISBON_PORTO, MADEIRA } from "../scripts/demo.ts";
import { SIGNED_OUT, test } from "./guests.ts";
import { arrive, inPage, navigate, useEverything } from "./hands.ts";
import { en, expect } from "./watch.ts";

const form = en.tripForm;

test("edit a trip that comes back from another city", async ({ page }) => {
  await page.goto("/trips");
  await page
    .getByRole("link", { name: LISBON_PORTO.name, exact: true })
    .click();
  await arrive(page, /^\/trips\/\d+$/, LISBON_PORTO.name);
  await page.getByRole("link", { name: en.trip.edit, exact: true }).click();
  await arrive(page, /^\/trips\/\d+\/edit$/, form.editTitle);
  await page.locator("summary", { hasText: en.filters.title }).click();
  await useEverything(page, {
    fields: [
      form.origins,
      form.destinations,
      form.returnOrigins,
      form.returnDestinations,
      form.minDays,
      form.maxDays,
      en.filters.travel,
      en.filters.passengers,
      form.name,
    ],
    boxes: [en.filters.leaveOn, en.filters.backOn, form.notify],
    selects: [en.filters.stops, form.interval, form.sources],
  });
  await page.getByRole("button", { name: form.save }).click();
  await arrive(page, /^\/trips\/\d+$/, LISBON_PORTO.name);
});

test.describe("someone else's trips", () => {
  test.use({
    storageState: SIGNED_OUT,
    // One pattern: Playwright takes a list of two for a value and its options.
    expected: [
      /^(400 GET .*\/trips|429 POST .*\/check|404 (GET|PATCH) .*\/trips\/\d+)$/,
    ],
  });

  const addTrip = async (page: Page, name: string) => {
    const answer = await page.request.post("/api/trips", {
      data: { ...MADEIRA, name },
    });
    expect(answer.ok(), "a trip made").toBe(true);
  };
  const scrolled = (page: Page) => page.evaluate(() => scrollY);

  test("a long list that fails once, left and come back to", async ({
    page,
    admin,
  }) => {
    await admin.guest(page);
    for (let number = 1; number <= 12; number++)
      await addTrip(page, `Trip ${number}`);
    await page.route("**/api/trips", (route) => route.fulfill({ status: 400 }));
    await page.goto("/trips");
    const retry = page.getByRole("button", { name: en.trips.retry });
    await retry.waitFor();
    await page.unroute("**/api/trips");
    await retry.click();
    await expect(page.locator("main")).toBeFocused();

    // The app returns to the place, not the browser, which does so only when
    // it comes back quickly.
    await page.evaluate(() => {
      history.scrollRestoration = "manual";
    });
    const last = page.getByRole("link", { name: "Trip 12", exact: true });
    await last.click();
    await arrive(page, /^\/trips\/\d+$/, "Trip 12");
    expect(await scrolled(page), "a page starts at its top").toBe(0);
    await page.goBack();
    await arrive(page, "/trips", en.trips.title);
    await expect(last).toBeInViewport();

    // Skipping to the content is no page to come back to.
    await navigate(page, en, "settings");
    const signOut = page.getByRole("button", { name: en.auth.signOut });
    await signOut.waitFor();
    await page.getByRole("link", { name: en.app.skipToContent }).focus();
    await page.keyboard.press("Enter");
    const main = page.locator("main");
    await expect(main).toBeFocused();
    expect(Math.round((await main.boundingBox())!.y), "main's start").toBe(0);
    await page.goBack();
    await arrive(page, "/trips", en.trips.title);
    await expect(last).toBeInViewport();

    // Opened by its address, a page starts at its top too. Not from the page
    // with the globe: Playwright's Firefox logs an error for a map worker that
    // a full load stops while it starts.
    await last.click();
    await arrive(page, /^\/trips\/\d+$/, "Trip 12");
    await page.goto("/settings");
    await arrive(page, "/settings", en.settings.title);
    await signOut.waitFor();
    expect(await scrolled(page), "a page starts at its top").toBe(0);
    // The account is removed next: no read may still be on its way.
    await page.waitForLoadState("networkidle");
  });

  test("a trip checked, then deleted elsewhere", async ({ page, admin }) => {
    await admin.guest(page);
    await addTrip(page, "Trip");
    // Without this the page's clock could not be moved later.
    await page.clock.install();
    await page.goto("/trips");
    await page.getByRole("link", { name: "Trip", exact: true }).click();
    await arrive(page, /^\/trips\/\d+$/, "Trip");

    // The server's answers about its checks, one after the other. The next
    // one is due, so the page keeps asking.
    const address = `/api${new URL(page.url()).pathname}`;
    const { trip, ...rest } = (await (
      await page.request.get(address)
    ).json()) as { trip: object };
    let lastCheckedAt = "2026-12-01T10:00:00Z";
    const answer = () => ({
      json: {
        ...rest,
        trip: { ...trip, lastCheckedAt, nextCheckAt: "2026-12-01T10:05:00Z" },
      },
    });
    const refusal = {
      status: 429,
      headers: { "Retry-After": "20" },
      json: { status: 429, title: "", detail: "", code: "checked_recently" },
    };
    await page.route(`**${address}`, (route) => route.fulfill(answer()));
    await page.route(`**${address}/check`, (route) => route.fulfill(refusal));
    const checkNow = page.getByRole("button", { name: en.trip.checkNow });
    const refused = page.locator("main").getByRole("alert");
    await checkNow.click();
    await expect(refused).toHaveCount(1);
    await page.clock.fastForward(60_000);
    await expect(refused).toHaveCount(0);

    await page.route(`**${address}/check`, (route) => route.fulfill(answer()));
    const queued = inPage(page, en.trip.checkQueued);
    await checkNow.click();
    await queued.waitFor();
    lastCheckedAt = "2026-12-01T10:05:00Z";
    await page.clock.fastForward(60_000);
    await queued.waitFor({ state: "hidden" });

    // The button pressed goes with the trip.
    await page.unroute(`**${address}`);
    await page.request.delete(address);
    await page.getByRole("button", { name: en.trip.pause }).click();
    await arrive(page, /^\/trips\/\d+$/, en.trip.notFoundTitle);
    await expect(page.locator("main")).toBeFocused();
  });
});
