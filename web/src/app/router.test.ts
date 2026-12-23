import type { RouteObject } from "react-router";
import { describe, expect, it, vi } from "vitest";
import { PAGES } from "../../../browser-check/pages";

// The routes as written; a real browser router needs a browser.
vi.mock("react-router", async (importOriginal) => ({
  ...(await importOriginal<typeof import("react-router")>()),
  createBrowserRouter: (routes: RouteObject[]) => ({ routes }),
}));
vi.stubGlobal("history", { state: {} });
vi.stubGlobal("window", new EventTarget());
const { router } = await import("./router");

/** The full path of every route that shows a page or redirects. */
function paths(routes: readonly RouteObject[], parent = ""): string[] {
  return routes.flatMap(({ path = "", children }) => {
    const full = path === "/" ? parent : `${parent}${path && "/"}${path}`;
    return children ? paths(children, full) : [full || "/"];
  });
}

describe("router", () => {
  it("has no page that the browser check does not open", () => {
    const walks = Object.keys(
      import.meta.glob("../../../browser-check/*.walk.ts"),
    ).map((file) => file.split("/").at(-1));
    expect(Object.keys(PAGES).sort()).toEqual(paths(router.routes).sort());
    expect(walks).toEqual(expect.arrayContaining(Object.values(PAGES)));
  });
});
