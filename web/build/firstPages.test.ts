import { readFileSync } from "node:fs";
import { runInNewContext } from "node:vm";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { FIRST_PAGES } from "../src/app/firstPages.ts";
import { detectLanguage, LANGUAGES } from "../src/app/i18n/language.ts";

const html = readFileSync(`${import.meta.dirname}/../index.html`, "utf8");
const script = /<script>(.*?)<\/script>/s.exec(html)?.[1] ?? "";
const ORIGIN = "https://fpt.test";

interface Link {
  rel?: string;
  as?: string;
  href?: string;
}

/** What the inline script of `index.html` does at an address. */
function open(pathname: string, languages: string[] = [], saved?: string) {
  const data = {
    pages: FIRST_PAGES.map((page) => ({
      ...page,
      files: ["/assets/page.js", "/assets/page.css"],
    })),
    texts: Object.fromEntries(LANGUAGES.map((name) => [name, [`/${name}.js`]])),
  };
  const links: Link[] = [];
  const fetch = vi.fn<(url: string, options: object) => Promise<void>>(() =>
    Promise.reject(new Error("offline")),
  );
  const window: {
    early?: {
      reads: Map<string, { stop: AbortController }>;
      tabs: { onmessage?: () => void };
    };
  } = {};
  runInNewContext(script, {
    window,
    document: {
      getElementById: () => ({ textContent: JSON.stringify(data) }),
      createElement: () => ({}),
      head: { append: (link: Link) => links.push(link) },
    },
    location: { pathname, origin: ORIGIN },
    localStorage: {
      getItem: (key: string) => (key === "fpt.language" ? saved : null),
    },
    navigator: { languages },
    BroadcastChannel: EventTarget,
    AbortController,
    setTimeout,
    fetch,
  });
  return { early: window.early, fetch, links };
}

beforeEach(() => vi.useFakeTimers());
afterEach(() => vi.useRealTimers());

it("starts the reads of an address, kept nowhere", () => {
  const { early, fetch } = open("/trips/42");
  const urls = ["/api/auth/status", "/api/trips/42", "/api/server"].map(
    (path) => ORIGIN + path,
  );
  expect(fetch.mock.calls).toEqual(
    urls.map((url) => {
      const signal = early?.reads.get(url)?.stop.signal;
      return [url, { cache: "no-store", signal }];
    }),
  );
  expect([...(early?.reads.keys() ?? [])]).toEqual(urls);
});

it("starts no read at an address it does not know", () => {
  for (const path of ["/trips/0", "/trips/new/x", "/settings/people", "/x"])
    expect(open(path).fetch).not.toHaveBeenCalled();
});

it("drops the reads once another tab tells who is signed in", () => {
  const { early } = open("/");
  early?.tabs.onmessage?.();
  expect(early?.reads.size).toBe(0);
});

it("ends the reads nobody took, and only those, after 25 seconds", () => {
  const { early } = open("/");
  const signals = [...(early?.reads.values() ?? [])].map(
    ({ stop }) => stop.signal,
  );
  // The app takes the first.
  early?.reads.delete(`${ORIGIN}/api/auth/status`);
  vi.advanceTimersByTime(24_999);
  expect(early?.reads.size).toBe(2);
  vi.advanceTimersByTime(1);
  expect(early?.reads.size).toBe(0);
  expect(signals.map(({ aborted }) => aborted)).toEqual([false, true, true]);
});

it("names the files of the page", () => {
  expect(open("/", ["en"]).links).toMatchObject([
    { rel: "modulepreload", href: "/assets/page.js" },
    { rel: "preload", as: "style", href: "/assets/page.css" },
    { rel: "modulepreload", href: "/en.js" },
  ]);
});

it("names the texts of the language the app starts in", () => {
  for (const saved of [undefined, "it", "en", "fr"])
    for (const languages of [[], ["it-IT"], ["fr-FR", "IT"], ["en-GB", "it"]])
      expect(open("/x", languages, saved).links).toMatchObject([
        { href: `/${detectLanguage(saved ?? null, languages)}.js` },
      ]);
});
