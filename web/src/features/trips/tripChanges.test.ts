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
      returnOrigins: ["OPO"],
    });
  });

  it("changes where an open jaw lands from what it shows", () => {
    const home = { ...start, tripType: "open_jaw", returnOrigins: ["OPO"] };
    const landing = (from: string[], to: string[]) =>
      tripChanges(
        { ...(home as TripFormValues), returnDestinations: from },
        { ...(home as TripFormValues), returnDestinations: to },
      ).returnDestinations;
    // None of its own: the origins, as the server has them.
    expect(landing([], ["MXP", "LIN", "BGY"])).toEqual({
      add: ["BGY"],
      remove: [],
    });
    expect(landing(["TRN", "BGY"], ["BGY"])).toEqual({
      add: [],
      remove: ["TRN"],
    });
    expect(landing(["BGY"], [])).toEqual([]);
  });

  it("sends both ends of the window", () => {
    expect(changes({ windowEnd: "2027-03-15" })).toEqual({
      earliestDeparture: "2027-03-01",
      latestReturn: "2027-03-15",
    });
  });
});
