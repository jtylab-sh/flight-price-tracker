import { afterEach, expect, it, vi } from "vitest";
import { takeEarly } from "./early";

const url = "https://fpt.test/api/trips";

afterEach(() => vi.unstubAllGlobals());

function start() {
  const read = {
    answer: Promise.resolve(new Response()),
    stop: new AbortController(),
  };
  vi.stubGlobal("early", { reads: new Map([[url, read]]) });
  return read;
}

it("gives each early answer out once, and only to a read", () => {
  const { answer } = start();
  const { signal: limit } = new AbortController();
  const take = (path = "", method = "GET") =>
    takeEarly(new Request(url + path, { method }), limit);
  expect(take("", "POST")).toBeUndefined();
  expect(take("/1")).toBeUndefined();
  expect(take()).toBe(answer);
  expect(take()).toBeUndefined();
  // Without the script of `index.html`.
  vi.unstubAllGlobals();
  expect(take()).toBeUndefined();
});

it("ends an answer at the limit of the call that took it", () => {
  const { stop } = start();
  const taker = new AbortController();
  void takeEarly(new Request(url), taker.signal);
  expect(stop.signal.aborted).toBe(false);
  const reason = new DOMException("too late", "TimeoutError");
  taker.abort(reason);
  expect(stop.signal.reason).toBe(reason);
});
