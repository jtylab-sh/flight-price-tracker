import { describe, expect, it } from "vitest";
import { emptyTripForm, newTripForm } from "./form";
import {
  refreshDelay,
  toFormValues,
  toNewTrip,
  tripStatus,
  withTrip,
  type PriceOption,
  type Trip,
} from "./trips";

const now = Date.parse("2027-01-11T09:00:00Z");
const at = (minutes: number) => new Date(now + minutes * 60_000).toISOString();
const best = { price: { amount: 8800, currency: "EUR" } } as PriceOption;
const madeira: Trip = {
  id: 1,
  name: "Madeira",
  tripType: "round_trip",
  origins: ["MXP", "LIN", "BGY"],
  destinations: ["FNC"],
  returnOrigins: [],
  returnDestinations: [],
  earliestDeparture: "2027-01-01",
  latestReturn: "2027-03-28",
  minStayDays: 5,
  maxStayDays: 7,
  currency: "EUR",
  checkIntervalMinutes: null,
  maxStops: null,
  maxTravelMinutes: null,
  departureWeekdays: [],
  returnWeekdays: [],
  passengers: 1,
  paused: false,
  newLowAlerts: true,
  weeklyDigest: true,
  status: "ok",
  lastCheckedAt: at(-60),
  nextCheckAt: at(300),
  lastError: null,
  best,
  createdAt: at(-600),
};
const trip = (change: Partial<Trip>): Trip => ({ ...madeira, ...change });

describe("tripStatus", () => {
  it("says checking while a check is due", () => {
    expect(tripStatus(trip({ nextCheckAt: at(0) }), now)).toBe("checking");
    expect(tripStatus(trip({ status: "pending", best: null }), now)).toBe(
      "noPrices",
    );
  });

  it("says over before anything else", () => {
    expect(
      tripStatus(
        trip({ status: "over", paused: true, nextCheckAt: null }),
        now,
      ),
    ).toBe("over");
  });

  it("puts paused first and failures before prices", () => {
    expect(tripStatus(trip({ paused: true, nextCheckAt: null }), now)).toBe(
      "paused",
    );
    expect(tripStatus(trip({ status: "failed" }), now)).toBe("failed");
    expect(tripStatus(madeira, now)).toBe("ok");
  });
});

describe("refreshDelay", () => {
  it("polls every 5 seconds while a check is due", () => {
    const due = trip({ nextCheckAt: new Date(now - 4_000).toISOString() });
    expect(refreshDelay([madeira, due], now)).toBe(5_000);
  });

  it("polls less often the longer a check is late, up to a minute", () => {
    expect(refreshDelay([trip({ nextCheckAt: at(-1) })], now)).toBe(30_000);
    expect(refreshDelay([trip({ nextCheckAt: at(-30) })], now)).toBe(60_000);
  });

  it("waits for the next check otherwise, and never without one", () => {
    expect(refreshDelay([madeira], now)).toBe(300 * 60_000);
    expect(refreshDelay([trip({ paused: true })], now)).toBe(false);
    expect(refreshDelay([trip({ nextCheckAt: null })], now)).toBe(false);
    expect(refreshDelay([], now)).toBe(false);
  });
});

describe("withTrip", () => {
  it("replaces a trip in place or adds it at the end", () => {
    const other = trip({ id: 2, name: "Reykjavik" });
    const renamed = trip({ name: "Funchal" });
    expect(withTrip([madeira, other], renamed)).toEqual([renamed, other]);
    expect(withTrip([madeira], other)).toEqual([madeira, other]);
  });
});

describe("form and API", () => {
  it("round-trips a trip through the form", () => {
    const values = toFormValues(madeira);
    expect(toNewTrip(values)).toEqual({
      name: "Madeira",
      origins: ["MXP", "LIN", "BGY"],
      destinations: ["FNC"],
      earliestDeparture: "2027-01-01",
      latestReturn: "2027-03-28",
      minStayDays: 5,
      maxStayDays: 7,
      checkIntervalMinutes: null,
      sources: null,
      maxStops: null,
      maxTravelMinutes: null,
      departureWeekdays: [],
      returnWeekdays: [],
      passengers: 1,
      newLowAlerts: true,
      weeklyDigest: true,
    });
    const chosen = toFormValues({ ...madeira, sources: ["ryanair"] });
    expect(toNewTrip(chosen).sources).toEqual(["ryanair"]);
  });

  it("sends the filters, and clears them with null or no days", () => {
    const filtered = trip({
      maxStops: 0,
      maxTravelMinutes: 360,
      departureWeekdays: ["friday", "saturday"],
      returnWeekdays: ["sunday"],
      passengers: 2,
    });
    const values = toFormValues(filtered);
    expect(toNewTrip(values)).toMatchObject({
      maxStops: 0,
      maxTravelMinutes: 360,
      departureWeekdays: ["friday", "saturday"],
      returnWeekdays: ["sunday"],
      passengers: 2,
    });
    const cleared = {
      ...values,
      maxStops: null,
      maxTravelMinutes: null,
      departureWeekdays: [],
      returnWeekdays: [],
    };
    expect(toNewTrip(cleared)).toMatchObject({
      maxStops: null,
      maxTravelMinutes: null,
      departureWeekdays: [],
      returnWeekdays: [],
      passengers: 2,
    });
  });

  it("sends a blank name as no name", () => {
    expect(toNewTrip({ ...emptyTripForm, name: "  " }).name).toBe(null);
  });
});

describe("what a trip sends, in the form", () => {
  it("starts a new trip from the defaults and an edit from the trip", () => {
    const defaults = { newLowAlerts: false, weeklyDigest: true };
    expect(toNewTrip(newTripForm(defaults))).toMatchObject(defaults);
    // Defaults not loaded: left out, so the server applies them.
    const unknown = toNewTrip(newTripForm());
    expect("newLowAlerts" in unknown || "weeklyDigest" in unknown).toBe(false);
    const own = trip({ newLowAlerts: true, weeklyDigest: false });
    expect(toNewTrip(toFormValues(own))).toMatchObject({
      newLowAlerts: true,
      weeklyDigest: false,
    });
  });
});
