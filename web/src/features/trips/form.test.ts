import { describe, expect, it } from "vitest";
import {
  changesFilters,
  checkTripForm,
  sameField,
  serverProblems,
  tripStart,
  type TripFormValues,
  type TripLimits,
} from "./form";
import type { Weekday } from "./filters";

const today = "2026-12-22";
const limits: TripLimits = {
  maxAirportPairs: 12,
  maxWindowDays: 186,
  maxStayDays: 30,
  maxNameLength: 100,
  maxDaysAhead: 365,
  stopChoices: [0, 1, 2],
  minTravelMinutes: 60,
  maxTravelMinutes: 2880,
  maxPassengers: 9,
};
const madeira: TripFormValues = {
  name: "Milan to Madeira",
  tripType: "round_trip",
  origins: ["MXP", "LIN", "BGY"],
  destinations: ["FNC"],
  returnOrigins: [],
  returnDestinations: [],
  windowStart: "2027-01-01",
  windowEnd: "2027-03-28",
  minDays: 5,
  maxDays: 7,
  intervalMinutes: null,
  sources: null,
  maxStops: null,
  maxTravelMinutes: null,
  departureWeekdays: [],
  returnWeekdays: [],
  passengers: 1,
  notify: null,
};
const check = (change: Partial<TripFormValues>) =>
  checkTripForm({ ...madeira, ...change }, today, limits);

describe("checkTripForm", () => {
  it("accepts the Madeira trip", () => {
    expect(check({})).toEqual({});
  });

  it("needs airports on both sides, never the same, within the pair limit", () => {
    expect(check({ origins: [] }).origins).toBe("required");
    expect(check({ destinations: [] }).destinations).toBe("required");
    expect(check({ destinations: ["FNC", "LIN"] }).destinations).toBe(
      "overlap",
    );
    const four = ["FNC", "PXO", "LIS", "OPO"];
    expect(check({ destinations: four }).destinations).toBe(undefined);
    expect(check({ destinations: [...four, "FAO"] }).destinations).toBe(
      "too_many",
    );
  });

  it("needs a window in order and within the longest window", () => {
    expect(check({ windowEnd: null }).window).toBe("required");
    expect(check({ windowEnd: "2027-01-01" }).window).toBe(
      "return_before_departure",
    );
    expect(check({ windowEnd: "2027-07-06" }).window).toBe(undefined);
    expect(check({ windowEnd: "2027-07-07" }).window).toBe("window_too_long");
  });

  it("needs a window long enough for the shortest stay", () => {
    expect(check({ windowEnd: "2027-01-05" }).minDays).toBe(
      "stay_longer_than_window",
    );
    expect(check({ windowEnd: "2027-01-06" })).toEqual({});
  });

  it("needs a new search that can still leave and starts soon enough", () => {
    const old = {
      ...madeira,
      windowStart: "2026-12-01",
      windowEnd: "2026-12-26",
    };
    expect(checkTripForm(old, today, limits).window).toBe("in_the_past");
    const lastChance = { ...old, windowEnd: "2026-12-27" };
    expect(checkTripForm(lastChance, today, limits)).toEqual({});
    const renamed = { ...old, name: "Old trip" };
    expect(checkTripForm(renamed, today, limits, old)).toEqual({});
    expect(
      check({ windowStart: "2027-12-23", windowEnd: "2028-01-30" }).window,
    ).toBe("too_far_ahead");
  });

  it("needs a stay within the limits, the longest not below the shortest", () => {
    expect(check({ minDays: null }).minDays).toBe("required");
    expect(check({ minDays: 0 }).minDays).toBe("out_of_range");
    expect(check({ maxDays: 31 }).maxDays).toBe("out_of_range");
    expect(check({ minDays: 7, maxDays: 5 }).maxDays).toBe("shorter_than_min");
    expect(check({ minDays: 7, maxDays: 7 })).toEqual({});
  });

  it("limits the name, counted like the server", () => {
    expect(check({ name: "" })).toEqual({});
    expect(check({ name: "x".repeat(101) }).name).toBe("too_long");
    expect(check({ name: "✈".repeat(100) }).name).toBe(undefined);
  });
});

describe("checkTripForm sources", () => {
  it("needs a source when the trip picks its own, and none for the default", () => {
    expect(check({ sources: [] }).sources).toBe("required");
    expect(check({ sources: ["ryanair"] })).toEqual({});
    const chosen = { ...madeira, sources: ["serpapi" as const] };
    expect(checkTripForm(chosen, today, limits, madeira)).toEqual({});
  });
});

describe("checkTripForm filters", () => {
  it("takes the server's stop choices, travel time range and party size", () => {
    expect(check({ maxStops: 0, maxTravelMinutes: 60, passengers: 9 })).toEqual(
      {},
    );
    expect(check({ maxStops: 3 }).stops).toBe("not_a_choice");
    expect(check({ maxTravelMinutes: 59 }).travel).toBe("out_of_range");
    expect(check({ maxTravelMinutes: 2881 }).travel).toBe("out_of_range");
    expect(check({ passengers: 0 }).passengers).toBe("out_of_range");
    expect(check({ passengers: 10 }).passengers).toBe("out_of_range");
    expect(check({ passengers: null }).passengers).toBe("required");
  });

  it("makes a changed filter a new search, but not the party", () => {
    const old = {
      ...madeira,
      windowStart: "2026-12-01",
      windowEnd: "2026-12-26",
    };
    const direct = { ...old, maxStops: 0 };
    expect(checkTripForm(direct, today, limits, old).window).toBe(
      "in_the_past",
    );
    expect(changesFilters(direct, old)).toBe(true);
    const party = { ...old, passengers: 3 };
    expect(checkTripForm(party, today, limits, old)).toEqual({});
    expect(changesFilters(party, old)).toBe(false);
    const leave = (...days: Weekday[]) => ({
      ...madeira,
      departureWeekdays: days,
    });
    expect(
      changesFilters(leave("friday", "monday"), leave("monday", "friday")),
    ).toBe(false);
    expect(changesFilters(leave("friday"), madeira)).toBe(true);
  });
});

describe("sameField", () => {
  it("tells whether a field changed since it was sent", () => {
    const moved = { ...madeira, windowEnd: "2027-03-27" };
    expect(sameField("window", madeira, moved)).toBe(false);
    expect(sameField("origins", madeira, moved)).toBe(true);
    expect(
      sameField("origins", madeira, { ...madeira, origins: ["MXP", "LIN"] }),
    ).toBe(false);
  });

  it("ignores the order of airports, as the server does", () => {
    const reordered = { ...madeira, origins: madeira.origins.toReversed() };
    expect(sameField("origins", madeira, reordered)).toBe(true);
  });
});

describe("serverProblems", () => {
  it("puts each rule on its form field, the first per field", () => {
    expect(
      serverProblems([
        { field: "destinations", code: "overlap" },
        { field: "latestReturn", code: "in_the_past" },
        { field: "earliestDeparture", code: "too_far_ahead" },
        { field: "checkIntervalMinutes", code: "not_a_choice" },
        { field: "maxTravelMinutes", code: "out_of_range" },
        { field: "passengers", code: "out_of_range" },
        { field: "tripType", code: "no_price_source" },
        { field: "returnOrigins", code: "required" },
        { field: "returnDestinations", code: "overlap" },
      ]),
    ).toEqual({
      tripType: "no_price_source",
      returnOrigins: "required",
      returnDestinations: "overlap",
      destinations: "overlap",
      window: "in_the_past",
      interval: "not_a_choice",
      travel: "out_of_range",
      passengers: "out_of_range",
    });
  });
});

describe("a trip's start from another page", () => {
  it("is read from the navigation state, or is none", () => {
    const start = { trip: { destinations: ["LIS"] }, cancelTo: "/explore" };
    expect(tripStart(start)).toBe(start);
    expect(tripStart(null)).toBeNull();
    expect(tripStart({ focusPage: true })).toBeNull();
  });
});
