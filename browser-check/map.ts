import type { BrowserContext } from "@playwright/test";
import { MAP_HOST } from "../screenshots/map-host.ts";

// The smallest style the globe can draw its arcs and markers on.
const STYLE = {
  version: 8,
  glyphs: "https://tiles.openfreemap.org/fonts/{fontstack}/{range}.pbf",
  sources: {},
  layers: [],
};

/**
 * Answers for the map host, so no walk depends on a free service on the
 * internet: a style without a map, and fonts without letters.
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
