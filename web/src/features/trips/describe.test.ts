import { MutationObserver, QueryClient } from "@tanstack/react-query";
import { describe, expect, it, vi } from "vitest";
import type { Schemas } from "../../api";
import { describeTripMutation, fromDraft, saysTrip } from "./describe";
import { emptyTripForm } from "./form";

const nothing: Schemas["TripDraft"] = {
  tripType: null,
  origins: [],
  destinations: [],
  returnOrigins: [],
  returnDestinations: [],
  earliestDeparture: null,
  latestReturn: null,
  minStayDays: null,
  maxStayDays: null,
  departureWeekdays: [],
  returnWeekdays: [],
  maxStops: null,
  maxTravelMinutes: null,
  passengers: null,
  notFound: [],
};
const stops = [0, 1, 2];

describe("fromDraft", () => {
  it("puts each value in its field", () => {
    const draft: Schemas["TripDraft"] = {
      tripType: "open_jaw",
      origins: ["MXP"],
      destinations: ["LIS"],
      returnOrigins: ["OPO"],
      returnDestinations: ["BGY"],
      earliestDeparture: "2027-01-12",
      latestReturn: "2027-02-23",
      minStayDays: 5,
      maxStayDays: 7,
      departureWeekdays: ["tuesday"],
      returnWeekdays: ["sunday"],
      maxStops: 0,
      maxTravelMinutes: 480,
      passengers: 2,
      notFound: ["Atlantis"],
    };
    expect(fromDraft(draft, stops)).toEqual({
      tripType: "open_jaw",
      origins: ["MXP"],
      destinations: ["LIS"],
      returnOrigins: ["OPO"],
      returnDestinations: ["BGY"],
      windowStart: "2027-01-12",
      windowEnd: "2027-02-23",
      minDays: 5,
      maxDays: 7,
      departureWeekdays: ["tuesday"],
      returnWeekdays: ["sunday"],
      maxStops: 0,
      maxTravelMinutes: 480,
      passengers: 2,
    });
  });

  it("leaves what the text does not say as in an empty form", () => {
    expect({ ...emptyTripForm, ...fromDraft(nothing, stops) }).toEqual(
      emptyTripForm,
    );
  });

  it("takes more stops than the form offers as any number", () => {
    const { maxStops } = fromDraft({ ...nothing, maxStops: 3 }, stops);
    expect(maxStops).toBeNull();
  });
});

describe("saysTrip", () => {
  it("is false only for a draft with nothing in it", () => {
    expect(saysTrip(nothing)).toBe(false);
    expect(saysTrip({ ...nothing, maxStops: 0 })).toBe(true);
    expect(saysTrip({ ...nothing, notFound: ["Atlantis"] })).toBe(true);
  });
});

describe("describeTripMutation", () => {
  it("forgets the text once the page is left", async () => {
    vi.useFakeTimers();
    const client = new QueryClient();
    const kept = () => client.getMutationCache().getAll().length;
    const page = new MutationObserver(client, {
      ...describeTripMutation,
      mutationFn: () => Promise.resolve(nothing),
    });
    const leave = page.subscribe(vi.fn());
    await page.mutate("Milan to Madeira");
    vi.advanceTimersByTime(60_000);
    expect(kept()).toBe(1);
    leave();
    vi.advanceTimersByTime(1_000);
    expect(kept()).toBe(0);
    vi.useRealTimers();
  });
});
