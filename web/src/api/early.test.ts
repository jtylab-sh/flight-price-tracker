import { afterEach, expect, it, vi } from "vitest";
import { dropEarly, takeEarly } from "./early";

const url = "https://fpt.test/api/trips";

afterEach(() => vi.unstubAllGlobals());

it("gives each early answer out once, and only to a read", () => {
  const answer = Promise.resolve(new Response());
  vi.stubGlobal("early", { reads: { [url]: answer } });
  expect(takeEarly(new Request(url, { method: "POST" }))).toBeUndefined();
  expect(takeEarly(new Request(`${url}/1`))).toBeUndefined();
  expect(takeEarly(new Request(url))).toBe(answer);
  expect(takeEarly(new Request(url))).toBeUndefined();
});

it("gives none once they are dropped, or without the script", () => {
  vi.stubGlobal("early", { reads: { [url]: Promise.resolve() } });
  dropEarly();
  expect(takeEarly(new Request(url))).toBeUndefined();
  vi.unstubAllGlobals();
  dropEarly();
  expect(takeEarly(new Request(url))).toBeUndefined();
});
