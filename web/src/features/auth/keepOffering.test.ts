import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { keepOffering } from "./keepOffering";

const MINUTE = 60_000;

/** Offers that stay open until `end` or an abort, as a browser's suggestion does. */
function openOffers() {
  const signals: AbortSignal[] = [];
  let end: (done: boolean) => void = () => undefined;
  const offer = (signal: AbortSignal, asked: () => void) => {
    signals.push(signal);
    asked();
    return new Promise<boolean>((resolve) => {
      end = resolve;
      signal.addEventListener("abort", () => {
        resolve(false);
      });
    });
  };
  const open = () => signals.filter(({ aborted }) => !aborted).length;
  return {
    offer,
    signals,
    open,
    end: (done: boolean) => {
      end(done);
    },
  };
}

beforeEach(() => vi.useFakeTimers());
afterEach(() => vi.useRealTimers());

describe("keepOffering", () => {
  it("renews an offer before the server forgets it, one open at a time", async () => {
    const { offer, signals, open } = openOffers();
    const stop = new AbortController();
    void keepOffering(offer, stop.signal);
    for (let minutes = 0; minutes < 60; minutes += 5) {
      const made = signals.length;
      await vi.advanceTimersByTimeAsync(5 * MINUTE);
      expect(signals.length).toBeGreaterThan(made);
      expect(open()).toBe(1);
    }
    stop.abort();
    expect(open()).toBe(0);
  });

  it("offers again at once after a person closed the prompt or was refused", async () => {
    const { offer, signals, end } = openOffers();
    const stop = new AbortController();
    void keepOffering(offer, stop.signal);
    await vi.advanceTimersByTimeAsync(5000);
    end(false);
    await vi.advanceTimersByTimeAsync(0);
    expect(signals).toHaveLength(2);
    stop.abort();
  });

  it("asks a browser that always refuses only now and then", async () => {
    const offer = vi.fn(() => Promise.resolve(false));
    const stop = new AbortController();
    void keepOffering(offer, stop.signal);
    await vi.advanceTimersByTimeAsync(MINUTE);
    expect(offer.mock.calls.length).toBeGreaterThan(1);
    expect(offer.mock.calls.length).toBeLessThan(5);
    stop.abort();
  });

  it("waits as long when the server's call is slow and then fails", async () => {
    const offer = vi.fn(
      () =>
        new Promise<boolean>((resolve) => {
          setTimeout(() => {
            resolve(false);
          }, 1500);
        }),
    );
    const stop = new AbortController();
    void keepOffering(offer, stop.signal);
    await vi.advanceTimersByTimeAsync(40_000);
    expect(offer).toHaveBeenCalledTimes(2);
    stop.abort();
  });

  it("ends after a sign-in and once stopped", async () => {
    const { offer, signals, end } = openOffers();
    void keepOffering(offer, new AbortController().signal);
    end(true);
    const stop = new AbortController();
    void keepOffering(offer, stop.signal);
    stop.abort();
    await vi.advanceTimersByTimeAsync(60 * MINUTE);
    expect(signals).toHaveLength(2);
  });
});
