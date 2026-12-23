import { createBrowserRouter, type DataRouter } from "react-router";
import { afterEach, describe, expect, it, vi } from "vitest";
import { queryClient } from "../../app/queryClient";
import { authStatusQuery } from "../../app/session/authStatus";
import { forgetInviteToken, inviteLoader } from "./invite";

const ORIGIN = "https://flights.example.com";
const FIRST = "a".repeat(64);
const SECOND = "b".repeat(64);

/** As much of a browser tab as the router needs, opened at `path`. */
function openTab(path: string) {
  const entries = [{ url: new URL(path, ORIGIN), state: null as unknown }];
  let at = 0;
  const tab = Object.assign(new EventTarget(), {
    // Replaced below by the entry's own: a getter here would be read once.
    location: entries[0]?.url ?? "",
    history: {
      get state() {
        return entries[at]?.state;
      },
      pushState(state: unknown, _: string, to: string) {
        entries.splice(at + 1, Infinity, { url: new URL(to, ORIGIN), state });
        at += 1;
      },
      replaceState(state: unknown, _: string, to?: string) {
        entries[at] = { url: new URL(to ?? tab.location, ORIGIN), state };
      },
    },
    document: { defaultView: null },
  });
  Object.defineProperty(tab, "location", { get: () => entries[at]?.url });
  vi.stubGlobal("window", tab);
  vi.stubGlobal("localStorage", { setItem: vi.fn() });
  return {
    tab,
    addresses: () => entries.map(({ url }) => url.pathname + url.hash),
    /** A link opened in the same tab, where only the fragment differs. */
    openFragment: (hash: string) => {
      tab.history.pushState(null, "", `/invite#${hash}`);
      tab.dispatchEvent(new Event("popstate"));
    },
  };
}

let router: DataRouter | undefined;

/** The app's invite route in a tab, and who is signed in. */
async function openInvite(path: string, username?: string) {
  const user = username
    ? ({ id: 1, username, isAdmin: true, locale: "en" } as const)
    : null;
  const status = { setupRequired: false, user, passkeys: false };
  queryClient.setQueryData(authStatusQuery.queryKey, status);
  const browser = openTab(path);
  router = createBrowserRouter(
    [
      { id: "invite", path: "/invite", loader: inviteLoader },
      { path: "/trips", loader: () => null },
    ],
    { window: browser.tab as unknown as Window },
  );
  await settled(router);
  return { ...browser, router };
}

const settled = (one: DataRouter) =>
  vi.waitFor(() => {
    expect(one.state.initialized).toBe(true);
    expect(one.state.navigation.state).toBe("idle");
    expect(one.state.revalidation).toBe("idle");
  });

const shown = (one: DataRouter) => one.state.loaderData.invite as unknown;

afterEach(() => {
  router?.dispose();
  forgetInviteToken();
  queryClient.clear();
  vi.unstubAllGlobals();
});

describe("an invite link", () => {
  it("gives its token to the page and leaves the address and the history", async () => {
    const { router, addresses } = await openInvite(`/invite#${FIRST}`);
    expect(shown(router)).toEqual({ token: FIRST, signedInAs: null });
    expect(addresses()).toEqual(["/invite"]);
  });

  it("replaces the one before it in the same tab", async () => {
    const { router, addresses, openFragment } = await openInvite(
      `/invite#${FIRST}`,
    );
    openFragment(SECOND);
    await settled(router);
    // The router runs no loader for a fragment: the page sees it and asks.
    expect(router.state.location.hash).toBe(`#${SECOND}`);
    await router.revalidate();
    await settled(router);
    expect(shown(router)).toEqual({ token: SECOND, signedInAs: null });
    expect(router.state.location.hash).toBe("");
    expect(addresses()).toEqual(["/invite", "/invite"]);
  });

  it("asks someone signed in, and leaves no trace for them either", async () => {
    const { router, addresses } = await openInvite(`/invite#${FIRST}`, "ada");
    expect(shown(router)).toEqual({ token: FIRST, signedInAs: "ada" });
    expect(addresses()).toEqual(["/invite"]);
  });

  it("is needed: without one there is no token, and the app for someone signed in", async () => {
    const out = await openInvite("/invite");
    expect(shown(out.router)).toEqual({ token: null, signedInAs: null });
    const signedIn = await openInvite("/invite", "ada");
    expect(signedIn.router.state.location.pathname).toBe("/trips");
  });
});
