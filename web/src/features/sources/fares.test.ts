import { describe, expect, it } from "vitest";
import {
  checkState,
  foundHalf,
  isPair,
  pricesOpenJaws,
  tripFound,
  type SourceCheck,
  type SourceInfo,
} from "./sources";

const now = Date.parse("2027-01-10T12:00:00Z");
const check = (change: Partial<SourceCheck>): SourceCheck => ({
  source: "travelpayouts",
  outcome: "answered",
  skipped: null,
  failure: null,
  hold: null,
  prices: 0,
  leftOut: 0,
  faresOut: 0,
  faresBack: 0,
  ...change,
});

describe("a check that found one way only", () => {
  const none = { prices: 0, faresOut: 0, faresBack: 0 };

  it("says which half it found when it has no price", () => {
    expect(foundHalf({ ...none, faresOut: 6 }, false)).toBe("out");
    expect(foundHalf({ ...none, faresBack: 3 }, false)).toBe("back");
    expect(foundHalf({ ...none, faresOut: 33, faresBack: 30 }, false)).toBe(
      "both",
    );
    expect(foundHalf(none, false)).toBeNull();
  });

  it("says nothing with prices, or for a one-way", () => {
    expect(
      foundHalf({ prices: 18, faresOut: 33, faresBack: 30 }, false),
    ).toBeNull();
    expect(foundHalf({ ...none, faresOut: 6 }, true)).toBeNull();
  });

  it("puts it in the answer's state, never as no flights", () => {
    expect(
      checkState(check({ prices: 0, faresOut: 6 }), undefined, now),
    ).toEqual({ key: "answered", prices: 0, leftOut: 0, found: "out" });
  });

  it("speaks for the whole check only when its sources agree", () => {
    const out = check({ prices: 0, faresOut: 6 });
    const back = check({ source: "ryanair", prices: 0, faresBack: 2 });
    const nothing = check({ source: "ryanair", prices: 0 });
    expect(tripFound([out, nothing], false)).toBe("out");
    expect(tripFound([out, back], false)).toBeNull();
    expect(tripFound([], false)).toBeNull();
  });
});

describe("isPair", () => {
  const option = {
    source: "travelpayouts" as const,
    returnDate: "2027-02-09",
    returnTicket: null,
  };
  const ticket = {
    price: { amount: 2700, currency: "EUR" as const },
    bookingUrl: null,
  };

  it("is two fares this app combined, never a one-way", () => {
    expect(isPair({ ...option, source: "ryanair" })).toBe(true);
    expect(isPair({ ...option, returnTicket: ticket })).toBe(true);
    expect(isPair(option)).toBe(false);
    expect(isPair({ ...option, source: "ryanair", returnDate: null })).toBe(
      false,
    );
  });
});

describe("pricesOpenJaws", () => {
  const info = (source: SourceInfo["source"], configured = true) =>
    ({ source, configured }) as SourceInfo;

  it("is true when a configured source other than SerpApi prices them", () => {
    expect(pricesOpenJaws([info("serpapi"), info("ryanair")])).toBe(true);
  });

  it("is false when SerpApi is the only configured source", () => {
    expect(
      pricesOpenJaws([info("serpapi"), info("travelpayouts", false)]),
    ).toBe(false);
  });

  it("is true on a server without sources, which takes any trip", () => {
    expect(pricesOpenJaws([info("ryanair", false)])).toBe(true);
  });
});
