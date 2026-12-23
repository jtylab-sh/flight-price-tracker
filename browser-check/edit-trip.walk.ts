import { LISBON_PORTO, MADEIRA } from "../scripts/demo.ts";
import { SIGNED_OUT, test } from "./guests.ts";
import { arrive, useEverything } from "./hands.ts";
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

test.describe("someone with a long list", () => {
  test.use({
    storageState: SIGNED_OUT,
    // One pattern: Playwright takes a list of two for a value and its options.
    expected: [
      /^(400 GET .*\/trips|429 POST .*\/check|404 (GET|PATCH) .*\/trips\/\d+)$/,
    ],
  });

  test("a list that fails once, and the last trip in it", async ({
    page,
    admin,
  }) => {
    await admin.guest(page);
    for (let number = 1; number <= 8; number++)
      await page.request.post("/api/trips", {
        data: { ...MADEIRA, name: `Trip ${number}` },
      });
    await page.route("**/api/trips", (route) => route.fulfill({ status: 400 }));
    // Without this the page's clock could not be moved later.
    await page.clock.install();
    await page.goto("/trips");
    const retry = page.getByRole("button", { name: en.trips.retry });
    await retry.waitFor();
    await page.unroute("**/api/trips");
    await retry.click();
    await expect(page.locator("main")).toBeFocused();

    // Back from a trip, the list is where it was left. The newest is first.
    const last = page.getByRole("link", { name: "Trip 1", exact: true });
    await last.click();
    await arrive(page, /^\/trips\/\d+$/, "Trip 1");
    expect(await page.evaluate(() => scrollY), "starts at its top").toBe(0);
    await page.goBack();
    await arrive(page, "/trips", en.trips.title);
    await expect(last).toBeInViewport();
    await last.click();
    await arrive(page, /^\/trips\/\d+$/, "Trip 1");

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
    await page.route(`**${address}`, (route) => route.fulfill(answer()));
    await page.route(
      `**${address}/check`,
      (route) =>
        route.fulfill({
          status: 429,
          headers: { "Retry-After": "20" },
          json: {
            status: 429,
            title: "",
            detail: "",
            code: "checked_recently",
          },
        }),
      { times: 1 },
    );
    const checkNow = page.getByRole("button", { name: en.trip.checkNow });
    const refusal = page.locator("main").getByRole("alert");
    await checkNow.click();
    await expect(refusal).toHaveCount(1);
    await page.clock.fastForward(60_000);
    await expect(refusal).toHaveCount(0);

    await page.route(`**${address}/check`, (route) => route.fulfill(answer()));
    const queued = page.getByText(en.trip.checkQueued);
    await checkNow.click();
    await queued.waitFor();
    lastCheckedAt = "2026-12-01T10:05:00Z";
    await page.clock.fastForward(60_000);
    await queued.waitFor({ state: "hidden" });

    // Deleted elsewhere: the button pressed goes with the trip.
    await page.unroute(`**${address}`);
    await page.request.delete(address);
    await page.getByRole("button", { name: en.trip.pause }).click();
    await arrive(page, /^\/trips\/\d+$/, en.trip.notFoundTitle);
    await expect(page.locator("main")).toBeFocused();
  });
});
