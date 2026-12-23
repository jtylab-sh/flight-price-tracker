import { describe, expect, it } from "vitest";
import { emptyTripForm, type TripFormValues } from "./form";
import { tripChanges } from "./tripChanges";

const start: TripFormValues = {
  ...emptyTripForm,
  name: "Lisbon",
  origins: ["MXP", "LIN"],
  destinations: ["LIS"],
  windowStart: "2027-03-01",
  windowEnd: "2027-03-31",
  minDays: 5,
  maxDays: 7,
  departureWeekdays: ["friday", "monday"],
  notify: { newLowAlerts: true, weeklyDigest: true },
};
const changes = (change: Partial<TripFormValues>) =>
  tripChanges(start, { ...start, ...change });

describe("tripChanges", () => {
  it("names only what the person changed", () => {
    expect(changes({})).toEqual({});
    expect(changes({ name: " Lisbon ", origins: ["LIN", "MXP"] })).toEqual({});
    expect(changes({ intervalMinutes: 720, name: "" })).toEqual({
      checkIntervalMinutes: 720,
      name: null,
    });
    expect(
      changes({ notify: { newLowAlerts: true, weeklyDigest: false } }),
    ).toEqual({ weeklyDigest: false });
    expect(changes({ departureWeekdays: ["friday"] })).toEqual({
      departureWeekdays: ["friday"],
    });
  });

  it("adds and removes airports one by one", () => {
    expect(changes({ origins: ["MXP", "BGY"] })).toEqual({
      origins: { add: ["BGY"], remove: ["LIN"] },
    });
  });

  it("changes the kind of trip with what that kind takes", () => {
    expect(changes({ tripType: "one_way" })).toEqual({
      tripType: "one_way",
      minStayDays: null,
      maxStayDays: null,
    });
    expect(changes({ tripType: "open_jaw", returnOrigins: ["OPO"] })).toEqual({
      tripType: "open_jaw",
      returnOrigins: { add: ["OPO"], remove: [] },
    });
  });
});
