import { describe, expect, it } from "vitest";
import {
  checkTripForm,
  emptyTripForm,
  type TripFormValues,
  type TripLimits,
} from "./form";
import { forType } from "./tripTypes";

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
const roundTrip: TripFormValues = {
  ...emptyTripForm,
  origins: ["MXP", "LIN", "BGY"],
  destinations: ["LIS"],
  windowStart: "2027-01-01",
  windowEnd: "2027-03-28",
  minDays: 5,
  maxDays: 7,
};
const oneWay = { ...roundTrip, tripType: "one_way" as const };
const openJaw = {
  ...roundTrip,
  tripType: "open_jaw" as const,
  returnOrigins: ["OPO"],
};
const check = (values: TripFormValues, saved?: TripFormValues) =>
  checkTripForm(values, today, limits, saved);

describe("forType", () => {
  it("keeps what the type takes and drops the rest", () => {
    const filled = {
      ...openJaw,
      returnDestinations: ["BGY"],
      returnWeekdays: ["sunday" as const],
    };
    expect(forType(filled)).toEqual(filled);
    expect(forType({ ...filled, tripType: "one_way" })).toEqual({
      ...filled,
      tripType: "one_way",
      minDays: null,
      maxDays: null,
      returnWeekdays: [],
      returnOrigins: [],
      returnDestinations: [],
    });
    expect(forType({ ...filled, tripType: "round_trip" })).toEqual({
      ...filled,
      tripType: "round_trip",
      returnOrigins: [],
      returnDestinations: [],
    });
  });
});

describe("checkTripForm for a one-way", () => {
  it("lets it leave on a single day, with no stay to fill in", () => {
    const oneDay = { windowStart: "2027-01-01", windowEnd: "2027-01-01" };
    expect(check({ ...oneWay, ...oneDay })).toEqual({});
    expect(check({ ...roundTrip, ...oneDay }).window).toBe(
      "return_before_departure",
    );
    expect(check({ ...oneWay, minDays: null, maxDays: 40 })).toEqual({});
    const backwards = { windowStart: "2027-01-02", windowEnd: "2027-01-01" };
    expect(check({ ...oneWay, ...backwards }).window).toBe(
      "return_before_departure",
    );
  });

  it("asks it to leave today or later, with no stay to fit", () => {
    const window = { windowStart: "2026-12-01", windowEnd: "2026-12-22" };
    expect(check({ ...oneWay, ...window })).toEqual({});
    const over = { ...window, windowEnd: "2026-12-21" };
    expect(check({ ...oneWay, ...over }).window).toBe("in_the_past");
  });
});

describe("checkTripForm for an open jaw", () => {
  it("needs its way back, never from an origin nor landing where it goes", () => {
    expect(check(openJaw)).toEqual({});
    const problems = (change: Partial<TripFormValues>) =>
      check({ ...openJaw, ...change });
    expect(problems({ returnOrigins: [] }).returnOrigins).toBe("required");
    expect(problems({ returnOrigins: ["OPO", "BGY"] }).returnOrigins).toBe(
      "overlap",
    );
    expect(problems({ returnDestinations: ["LIS"] }).returnDestinations).toBe(
      "overlap",
    );
    expect(problems({ returnDestinations: ["OPO"] }).returnDestinations).toBe(
      "overlap",
    );
    expect(problems({ returnDestinations: ["VRN"] })).toEqual({});
  });

  it("counts its routes out and back together", () => {
    // 3 out to LIS, then back from 3 airports to the 3 origins: 3 + 9.
    const three = ["OPO", "FAO", "VGO"];
    expect(check({ ...openJaw, returnOrigins: three })).toEqual({});
    expect(check({ ...openJaw, returnOrigins: [...three, "SVQ"] })).toEqual({
      returnOrigins: "too_many",
    });
  });
});

describe("checkTripForm across types", () => {
  it("never checks what the type does not take", () => {
    const hidden = { returnOrigins: ["MXP"], returnDestinations: ["LIS"] };
    expect(check({ ...roundTrip, ...hidden })).toEqual({});
    expect(check({ ...oneWay, minDays: 40 })).toEqual({});
  });

  it("makes another type a new search", () => {
    const old = {
      ...roundTrip,
      windowStart: "2026-12-01",
      windowEnd: "2026-12-26",
    };
    expect(check({ ...old, name: "Renamed" }, old)).toEqual({});
    expect(
      check(
        {
          ...old,
          ...openJaw,
          ...{ windowStart: old.windowStart, windowEnd: old.windowEnd },
        },
        old,
      ).window,
    ).toBe("in_the_past");
    // A one-way of the same days can still leave.
    expect(check({ ...old, tripType: "one_way" }, old)).toEqual({});
  });
});
