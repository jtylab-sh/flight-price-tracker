import type { BrowserContext, Page } from "@playwright/test";
import { MAP_HOST } from "../screenshots/map-host.ts";

// The smallest style the globe can draw its arcs and markers on, and one
// layer of tiles: the map's worker asks for those itself.
const HOST = "https://tiles.openfreemap.org";
const TILES = `${HOST}/planet/`;
const STYLE = {
  version: 8,
  glyphs: `${HOST}/fonts/{fontstack}/{range}.pbf`,
  sources: {
    planet: { type: "vector", tiles: [`${TILES}{z}/{x}/{y}.pbf`] },
  },
  layers: [
    { id: "water", type: "fill", source: "planet", "source-layer": "water" },
  ],
};

/**
 * Answers for the map host, so no walk depends on a free service on the
 * internet: a style with empty tiles, and fonts without letters.
 */
export async function serveMap(context: BrowserContext) {
  await context.route(MAP_HOST, async (route) => {
    const { pathname } = new URL(route.request().url());
    const headers = { "access-control-allow-origin": "*" };
    if (pathname.startsWith("/styles/"))
      await route.fulfill({ headers, json: STYLE });
    else await route.fulfill({ headers, body: "" });
  });
}

/**
 * Opens a page with the globe and waits until the map's worker has asked for
 * a tile, where the browser can draw a globe. A tile that the content security
 * policy refuses is never asked for, and nothing on the page says so.
 */
export async function openWithTiles(page: Page, path: string) {
  const tile = page.waitForRequest((request) =>
    request.url().startsWith(TILES),
  );
  tile.catch(() => undefined);
  await page.goto(path);
  const draws = await page.evaluate(() =>
    Boolean(document.createElement("canvas").getContext("webgl2")),
  );
  if (draws) await tile;
}
