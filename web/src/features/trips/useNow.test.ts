import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { getNow, subscribe, TICK_MS } from "./useNow";

describe("the shared clock of useNow", () => {
  beforeEach(() => {
    vi.useFakeTimers({ now: new Date("2027-01-11T09:00:00Z") });
  });
  afterEach(() => {
    vi.useRealTimers();
  });

  it("ticks every half minute while someone listens, then stops", () => {
    const listener = vi.fn();
    const stop = subscribe(listener);
    const start = getNow();
    vi.advanceTimersByTime(TICK_MS - 1);
    expect(getNow()).toBe(start);
    vi.advanceTimersByTime(1);
    expect(listener).toHaveBeenCalledTimes(1);
    expect(getNow()).toBe(start + TICK_MS);
    stop();
    expect(vi.getTimerCount()).toBe(0);
  });

  it("shares one timer between listeners", () => {
    const stops = [subscribe(vi.fn()), subscribe(vi.fn())];
    expect(vi.getTimerCount()).toBe(1);
    for (const stop of stops) stop();
  });

  it("is caught up when read with nobody listening", () => {
    const before = getNow();
    vi.advanceTimersByTime(5 * 60_000);
    expect(getNow()).toBe(before + 5 * 60_000);
  });
});
