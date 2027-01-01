import { expect, type BrowserContext, type Page } from "@playwright/test";
import { MAP_HOST } from "../screenshots/map-host.ts";

// The smallest style the globe can draw its arcs and markers on, one layer of
// tiles, which the map's worker asks for itself, and one layer that needs a
// picture of the icon sheet, from the zoom where the real map's first icons
// start. It covers the world: wherever somebody zooms in, a tile needs it.
const HOST = "https://tiles.openfreemap.org";
const TILES = `${HOST}/planet/`;
const ICONS = `${HOST}/icons`;
const DOT = { x: 0, y: 0, width: 1, height: 1, pixelRatio: 1 };
const DOT_PNG =
  "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";
const WORLD = [
  [-180, -85],
  [180, -85],
  [180, 85],
  [-180, 85],
  [-180, -85],
];
const STYLE = {
  version: 8,
  sprite: ICONS,
  glyphs: `${HOST}/fonts/{fontstack}/{range}.pbf`,
  sources: {
    planet: { type: "vector", tiles: [`${TILES}{z}/{x}/{y}.pbf`] },
    world: { type: "geojson", data: { type: "Polygon", coordinates: [WORLD] } },
  },
  layers: [
    { id: "water", type: "fill", source: "planet", "source-layer": "water" },
    {
      id: "dots",
      type: "fill",
      source: "world",
      minzoom: 3,
      paint: { "fill-pattern": "dot" },
    },
  ],
};

/**
 * Answers for the map host, so no walk depends on a free service on the
 * internet: a style with empty tiles, fonts without letters and
 * an icon sheet of one dot.
 */
export async function serveMap(context: BrowserContext) {
  await context.route(MAP_HOST, async (route) => {
    const { pathname } = new URL(route.request().url());
    const headers = { "access-control-allow-origin": "*" };
    if (pathname.startsWith("/styles/"))
      await route.fulfill({ headers, json: STYLE });
    else if (/^\/icons(@2x)?\.json$/.test(pathname))
      await route.fulfill({ headers, json: { dot: DOT } });
    else if (/^\/icons(@2x)?\.png$/.test(pathname))
      await route.fulfill({
        headers,
        contentType: "image/png",
        body: Buffer.from(DOT_PNG, "base64"),
      });
    else await route.fulfill({ headers, body: "" });
  });
}

/**
 * Opens a page with the globe and waits until the map's worker has asked for
 * a tile, where the browser can draw a globe. A tile that the content security
 * policy refuses is never asked for, and nothing on the page says so. Tells
 * whether the browser can draw a globe.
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
  return draws;
}

/**
 * Zooms in on the globe until the map asks for its icon sheet, which it must
 * not have done while the globe opened, and then until it asks for more tiles.
 */
export async function zoomToIcons(page: Page) {
  let asked = false;
  page.on("request", (request) => {
    asked ||= request.url().startsWith(ICONS);
  });
  const missing: string[] = [];
  page.on("console", (message) => {
    if (message.text().includes("could not be loaded"))
      missing.push(message.text());
  });
  if (!(await openWithTiles(page, "/trips"))) return;
  await page.locator('[data-globe="ready"]').waitFor();
  expect(asked, "the icon sheet, before anyone zooms in").toBe(false);

  const sheet = page.waitForResponse(`${ICONS}*.png`);
  await page.locator("[data-globe] canvas").focus();
  await expect(async () => {
    await page.keyboard.press("=");
    await expect.poll(() => asked, { timeout: 1000 }).toBe(true);
  }).toPass({ timeout: 30_000 });
  await (await sheet).finished();
  const tile = page.waitForRequest((request) =>
    request.url().startsWith(TILES),
  );
  await page.keyboard.press("=");
  await tile;
  expect(missing, "icons the map did not find").toEqual([]);
}
