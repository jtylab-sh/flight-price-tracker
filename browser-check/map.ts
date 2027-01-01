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
/** One red pixel. */
const DOT_PNG =
  "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGP4z8DwHwAFAAH/iZk9HQAAAABJRU5ErkJggg==";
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

const canvas = (page: Page) => page.locator("[data-globe] canvas");

/** Zooms in by keyboard, a step at a time, until `done`. */
async function zoomUntil(page: Page, done: () => boolean) {
  await canvas(page).focus();
  await expect(async () => {
    await page.keyboard.press("=");
    await expect.poll(done, { timeout: 1000 }).toBe(true);
  }).toPass({ timeout: 30_000 });
}

/** Waits until the globe draws the red dot of the icon sheet. */
async function seeDots(page: Page) {
  const drawn = async () => {
    const picture = (await canvas(page).screenshot()).toString("base64");
    return page.evaluate(async (base64) => {
      const bytes = Uint8Array.from(atob(base64), (c) => c.charCodeAt(0));
      const image = await createImageBitmap(new Blob([bytes]));
      const copy = new OffscreenCanvas(image.width, image.height);
      const context = copy.getContext("2d")!;
      context.drawImage(image, 0, 0);
      const { data } = context.getImageData(0, 0, image.width, image.height);
      return data.some(
        (red, at) =>
          at % 4 === 0 && red > 240 && data[at + 1]! + data[at + 2]! < 20,
      );
    }, picture);
  };
  await expect.poll(drawn, "the icons on the globe").toBe(true);
}

/**
 * Zooms in on the globe until the map asks for its icon sheet, which it must
 * not have done while the globe opened, and draws its icons.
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
  await zoomUntil(page, () => asked);
  await seeDots(page);
  expect(missing, "icons the map did not find").toEqual([]);
}

/**
 * Zooms in while the icon sheet fails twice and then comes: the map asks for
 * it again, with a pause however many tiles need it, and draws its icons.
 */
export async function iconsAfterFailures(page: Page) {
  const asked: number[] = [];
  await page.route(`${ICONS}*.json`, async (route) => {
    asked.push(Date.now());
    if (asked.length > 2) await route.fallback();
    else
      await route.fulfill({
        status: 503,
        headers: { "access-control-allow-origin": "*" },
      });
  });
  if (!(await openWithTiles(page, "/trips"))) return;
  await page.locator('[data-globe="ready"]').waitFor();
  await zoomUntil(page, () => asked.length > 2);
  await seeDots(page);
  const pauses = asked.slice(1).map((time, index) => time - asked[index]!);
  // A little under the map's 5 seconds: the walk hears of a request late.
  expect(Math.min(...pauses), "the pause between tries").toBeGreaterThan(4000);
}
