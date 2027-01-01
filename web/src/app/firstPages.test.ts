import { matchRoutes, type RouteObject } from "react-router";
import { beforeEach, expect, it, vi } from "vitest";
import { PAGES } from "../../../browser-check/pages";
import { FIRST_PAGES } from "./firstPages";

// The routes as written; a real browser router needs a browser.
vi.mock("react-router", async (importOriginal) => ({
  ...(await importOriginal<typeof import("react-router")>()),
  createBrowserRouter: (routes: RouteObject[]) => ({ routes }),
}));

const ORIGIN = "https://fpt.test";
const asked = new Set<string>();
const status = {
  setupRequired: false,
  user: { id: 1, username: "ada", isAdmin: true, locale: "en" },
  passkeys: false,
};
const Base = Request;
vi.stubGlobal(
  "Request",
  class extends Base {
    constructor(address: string, options: RequestInit) {
      super(new URL(address, ORIGIN), options);
    }
  },
);
vi.stubGlobal("fetch", ({ url }: Request) => {
  const { pathname } = new URL(url);
  asked.add(pathname);
  const isStatus = pathname === "/api/auth/status";
  return Promise.resolve(Response.json(isStatus ? status : []));
});
vi.stubGlobal("history", { state: {} });
vi.stubGlobal("window", new EventTarget());
vi.stubGlobal("location", { hash: "" });
Object.assign(window, { location });

const NOBODY_TOOK = `${ORIGIN}/api/nobody`;
vi.stubGlobal("early", {
  reads: new Map([[NOBODY_TOOK, Promise.resolve(new Response())]]),
  stop: new AbortController(),
  tabs: new EventTarget(),
});
const { router } = await import("./router");
const { queryClient } = await import("./queryClient");

beforeEach(() => {
  queryClient.clear();
  asked.clear();
});

const addresses = Object.keys(PAGES).map((path) =>
  path.replace(":id", "42").replace("*", "nowhere"),
);
const firstPage = (path: string) =>
  FIRST_PAGES.find(({ address }) => new RegExp(address).test(path));

/** What the routes of an address ask the server for as it opens. */
async function readsOf(path: string) {
  const request = new Base(ORIGIN + path);
  const matches = matchRoutes(router.routes, path) ?? [];
  await Promise.all(
    matches.map(({ route, params }) =>
      typeof route.loader === "function"
        ? route.loader({ request, params } as never)
        : null,
    ),
  );
  return [...asked].sort();
}

// A page with an address of its own here loads as fast as it can only while
// the two agree: a read missing here waits for the scripts, and one too many
// is a call for nothing.
it.each(addresses.filter(firstPage))(
  "asks for the same as the routes of %s",
  async (path) => {
    const reads = firstPage(path)?.reads.map((read) =>
      read.replace("{id}", "42"),
    );
    expect(reads?.sort()).toEqual(await readsOf(path));
  },
);

it("has no address that the router does not have", () => {
  const found = new Set(addresses.map(firstPage));
  expect(FIRST_PAGES.filter((page) => !found.has(page))).toEqual([]);
});

it("keeps nothing that the routes did not take as the page opened", () => {
  expect(globalThis.early?.reads.size).toBe(0);
});
