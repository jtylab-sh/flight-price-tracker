import { arrive, choose, navigate, useEverything } from "./hands.ts";
import { en, test } from "./watch.ts";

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
  await choose(page, explore.month, 1);
  // The new month's fares, not the last ones still on screen.
  await page.locator("section[aria-busy=false] li button").first().click();
  await page.getByRole("link", { name: explore.track }).click();
  await arrive(page, "/trips/new", tripForm.addTitle);
  await page.getByRole("link", { name: tripForm.cancel, exact: true }).click();
  await arrive(page, "/explore", explore.title);
});
