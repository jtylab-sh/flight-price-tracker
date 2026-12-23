import { arrive, choose, navigate, useEverything } from "./hands.ts";
import { en, expect, test } from "./watch.ts";

const { explore, tripForm } = en;

test("explore, then make a destination a trip", async ({ page }) => {
  await page.goto("/trips");
  await navigate(page, en, "explore");
  await useEverything(page, {
    fields: [
      explore.from,
      explore.maxPrice,
      tripForm.minDays,
      tripForm.maxDays,
    ],
    boxes: [en.filters.stops],
    selects: [explore.month],
  });
  await page.evaluate(() => scrollTo(0, 40));
  const before = page.url();
  await choose(page, explore.month, 2);
  await page.waitForURL(({ href }) => href !== before);
  // The new month's fares, not the last ones still on screen.
  const fare = page.locator("section[aria-busy=false] li button").first();
  await fare.waitFor();
  expect(
    await page.evaluate(() => scrollY),
    "not back at the top",
  ).toBeGreaterThan(0);
  await fare.click();
  await page.getByRole("link", { name: explore.track }).click();
  await arrive(page, "/trips/new", tripForm.addTitle);
  await page.getByRole("link", { name: tripForm.cancel, exact: true }).click();
  await arrive(page, "/explore", explore.title);
});
