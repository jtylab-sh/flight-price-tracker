import type { Route } from "@playwright/test";
import {
  arrive,
  choose,
  comeBack,
  hold,
  navigate,
  selectOf,
  typeSlowly,
  useEverything,
} from "./hands.ts";
import { iconsAfterFailures, openWithTiles, zoomToIcons } from "./map.ts";
import { en, expect, test } from "./watch.ts";

const { explore, tripForm } = en;

test.use({ expected: [/^503 GET \/api\/explore$/] });

test("explore, then make a destination a trip", async ({ page }) => {
  await openWithTiles(page, "/trips");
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
  const month = selectOf(page, explore.month);
  const before = (await month.textContent())!;
  await choose(page, explore.month, 2, "none");
  // The address changes before the page does: the last fares would pass for
  // the new month's, and a jump to the top would come after the look.
  await expect(month).not.toHaveText(before);
  const fare = page.locator("section[aria-busy=false] li button").first();
  await fare.waitFor();
  expect(await page.evaluate(() => scrollY), "the page stays put").toBe(40);
  await fare.click();
  await page.getByRole("link", { name: explore.track }).click();
  await arrive(page, "/trips/new", tripForm.addTitle);
  await page.getByRole("link", { name: tripForm.cancel, exact: true }).click();
  await arrive(page, "/explore", explore.title);

  // The price source is down for a while. The button goes when pressed.
  const down = (route: Route) => route.fulfill({ status: 503 });
  await page.route("**/api/explore?*", down);
  await choose(page, explore.month, 3);
  const retry = page.getByRole("button", { name: explore.retry });
  await retry.waitFor();
  await page.unroute("**/api/explore?*", down);
  await retry.click();
  await expect(page.locator("main")).toBeFocused();
  await fare.waitFor();
});

test("zoom in on the globe until it shows icons", async ({ page }) => {
  await zoomToIcons(page);
});

test("the globe's icons come after failed downloads", async ({ page }) => {
  await iconsAfterFailures(page);
});

test.describe("the trips cannot be read", () => {
  // Refused, not failed: a refusal is not tried again.
  test.use({ expected: [/^403 GET \/api\/trips$/] });

  test("what is typed stays while they are read again", async ({ page }) => {
    const refuse = (route: Route) => route.fulfill({ status: 403 });
    await page.route("**/api/trips", refuse);
    await page.goto("/explore");
    await arrive(page, "/explore", explore.title);
    const from = page.getByRole("combobox", { name: explore.from });
    await from.click();
    await typeSlowly(page, "mi");
    await page.unroute("**/api/trips", refuse);
    const trips = await hold(page, "**/api/trips");
    await comeBack(page);
    await trips.asked;
    await typeSlowly(page, "lan");
    await expect(from).toHaveValue("milan");
    const answered = page.waitForResponse("**/api/trips");
    trips.release();
    await answered;
    await typeSlowly(page, "o");
    await expect(from).toHaveValue("milano");
  });
});
