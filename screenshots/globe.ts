// What the globe shots do on the Trips page before the picture: they
// prove in a real browser what the app cannot show on the maintainer's
// machine.
import type { BrowserContext, Page } from "playwright";
import { MADEIRA } from "../scripts/demo.ts";

/** The host the map's style, tiles and fonts come from. */
export const MAP_HOST = "https://tiles.openfreemap.org/**";

interface Saved {
  status: number;
  headers: Record<string, string>;
  body: Buffer;
}
const saved = new Map<string, Promise<Saved>>();

/**
 * Serves the map host's answers from memory: each URL is fetched once for
 * the whole run, not once per picture, so a slow host costs one wait, not
 * one per shot. A fetch that fails is not kept, and the page gets the
 * failure (the globe then leaves a gap or keeps its disc, as for anyone).
 */
export async function mapFromMemory(context: BrowserContext) {
  await context.route(MAP_HOST, async (route) => {
    const url = route.request().url();
    let answer = saved.get(url);
    if (!answer) {
      answer = route.fetch().then(async (response) => ({
        status: response.status(),
        // The body comes decoded: its encoding and length no longer apply.
        headers: Object.fromEntries(
          Object.entries(response.headers()).filter(
            ([name]) => !["content-encoding", "content-length"].includes(name),
          ),
        ),
        body: await response.body(),
      }));
      saved.set(url, answer);
    }
    try {
      await route.fulfill(await answer);
    } catch {
      saved.delete(url);
      await route.abort();
    }
  });
}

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
