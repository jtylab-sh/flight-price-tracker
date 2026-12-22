// What the globe shots do on the Trips page before the picture: they
// prove in a real browser what the app cannot show on the maintainer's
// machine.
import type { Page } from "playwright";
import { MADEIRA } from "../scripts/demo.ts";

/** The host the map's style, tiles and fonts come from. */
export const MAP_HOST = "https://tiles.openfreemap.org/**";

const drawn = (page: Page) => page.locator('[data-globe="ready"]').waitFor();
const canvas = (page: Page) => page.locator("[data-globe] canvas");

/** Points at the trip in the list, which lights up its arcs. */
export async function hoverTrip(page: Page) {
  await drawn(page);
  await page.getByRole("link", { name: MADEIRA.name, exact: true }).hover();
  await page.waitForTimeout(500);
}

/**
 * Clicks the middle of the globe, which the camera centres on the trip's
 * arcs, and checks that it opens the trip; then comes back.
 */
export async function clickArc(page: Page) {
  await drawn(page);
  await canvas(page).click();
  await page.waitForURL("**/trips/1");
  console.log(`arc click opened ${new URL(page.url()).pathname}`);
  await page.goBack();
  await page.getByRole("heading", { level: 1 }).waitFor();
}
