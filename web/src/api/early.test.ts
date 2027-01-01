import { afterEach, expect, it, vi } from "vitest";
import { dropEarly, takeEarly } from "./early";

const url = "https://fpt.test/api/trips";
const { signal: limit } = new AbortController();

afterEach(() => vi.unstubAllGlobals());

it("gives each early answer out once, and only to a read", () => {
  const answer = Promise.resolve(new Response());
  vi.stubGlobal("early", { reads: new Map([[url, answer]]) });
  expect(
    takeEarly(new Request(url, { method: "POST" }), limit),
  ).toBeUndefined();
  expect(takeEarly(new Request(`${url}/1`), limit)).toBeUndefined();
  expect(takeEarly(new Request(url), limit)).toBe(answer);
  expect(takeEarly(new Request(url), limit)).toBeUndefined();
});

it("gives none once they are dropped, or without the script", () => {
  vi.stubGlobal("early", { reads: new Map([[url, Promise.resolve()]]) });
  dropEarly();
  expect(takeEarly(new Request(url), limit)).toBeUndefined();
  vi.unstubAllGlobals();
  dropEarly();
  expect(takeEarly(new Request(url), limit)).toBeUndefined();
});

it("ends an answer at the limit of the call that took it", () => {
  const stop = new AbortController();
  const taker = new AbortController();
  vi.stubGlobal("early", { reads: new Map([[url, Promise.resolve()]]), stop });
  void takeEarly(new Request(url), taker.signal);
  expect(stop.signal.aborted).toBe(false);
  const reason = new DOMException("too late", "TimeoutError");
  taker.abort(reason);
  expect(stop.signal.reason).toBe(reason);
});
