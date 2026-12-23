import { ApiError, type Schemas } from "../../api";
import type { TripFormValues } from "./form";
import { forType } from "./tripTypes";

export type Trip = Schemas["Trip"];
export type TripDetail = Schemas["TripDetail"];
export type PriceOption = Schemas["PriceOption"];

/** Where a trip stands, as the screens show it. */
export type TripStatus =
  "checking" | "paused" | "noSource" | "failed" | "noPrices" | "ok" | "over";

/**
 * A due check counts as running: the checker takes due trips one by one. A
 * trip that is over (no departure can still happen) is only that; one that
 * no source on the server prices is not checked at all.
 */
export function tripStatus(trip: Trip, now: number): TripStatus {
  if (trip.status === "over") return "over";
  if (trip.paused) return "paused";
  if (trip.status === "no_source") return "noSource";
  if (trip.nextCheckAt !== null && Date.parse(trip.nextCheckAt) <= now)
    return "checking";
  if (trip.status === "failed") return "failed";
  return trip.best ? "ok" : "noPrices";
}

const POLL_MS = 5_000;
const MAX_POLL_MS = 60_000;
// setTimeout's longest delay; beyond it the timer fires at once.
const MAX_DELAY_MS = 2 ** 31 - 1;

/**
 * When to read trips again: while a check is due, every 5 seconds at first
 * and less often the longer it is late (half its lateness, at most a
 * minute); else when the next check is; else never (pages still refresh on
 * focus).
 */
export function refreshDelay(
  trips: readonly Trip[],
  now: number,
): number | false {
  const next = trips
    .filter((trip) => !trip.paused && trip.nextCheckAt !== null)
    .map((trip) => Date.parse(trip.nextCheckAt ?? ""));
  if (next.length === 0) return false;
  const wait = Math.min(...next) - now;
  if (wait <= 0) return Math.min(Math.max(-wait / 2, POLL_MS), MAX_POLL_MS);
  return Math.min(Math.max(wait, POLL_MS), MAX_DELAY_MS);
}

/** The list with `trip` in it, replaced in place or added at the end. */
export function withTrip(list: readonly Trip[], trip: Trip): Trip[] {
  const found = list.some(({ id }) => id === trip.id);
  return found
    ? list.map((each) => (each.id === trip.id ? trip : each))
    : [...list, trip];
}

/** A detail to show before the real one arrives, from the list's entry. */
export function detailFromList(trip: Trip): TripDetail {
  return { trip, cheapest: trip.best ? [trip.best] : [], history: [] };
}

/** Whether two lists hold the same airports, in any order. */
const sameAirports = (a: readonly string[], b: readonly string[]) =>
  a.length === b.length && a.every((code) => b.includes(code));

/** An open jaw back to where it started has no airports of its own to land at. */
const ownLanding = (
  returnDestinations: readonly string[],
  origins: readonly string[],
) => (sameAirports(returnDestinations, origins) ? [] : [...returnDestinations]);

export function toFormValues(trip: Trip): TripFormValues {
  return {
    name: trip.name ?? "",
    tripType: trip.tripType,
    origins: trip.origins,
    destinations: trip.destinations,
    returnOrigins: trip.returnOrigins,
    returnDestinations: ownLanding(trip.returnDestinations, trip.origins),
    windowStart: trip.earliestDeparture,
    windowEnd: trip.latestReturn,
    minDays: trip.minStayDays,
    maxDays: trip.maxStayDays,
    intervalMinutes: trip.checkIntervalMinutes,
    sources: trip.sources ?? null,
    maxStops: trip.maxStops,
    maxTravelMinutes: trip.maxTravelMinutes,
    departureWeekdays: trip.departureWeekdays,
    returnWeekdays: trip.returnWeekdays,
    passengers: trip.passengers,
    notify: {
      newLowAlerts: trip.newLowAlerts,
      weeklyDigest: trip.weeklyDigest,
    },
  };
}

/**
 * The request body for checked form values: a new trip, or an edited one for
 * `tripChanges` to compare. A filter is cleared with null, or an empty list of days; so is what
 * the trip's type does not take (a one-way's stay and return days, the
 * return airports of any trip but an open jaw). An open jaw back to its
 * origins sends no landing airports, so it follows them.
 */
export function toNewTrip(form: TripFormValues) {
  const values = forType(form);
  return {
    name: values.name.trim() || null,
    tripType: values.tripType,
    origins: values.origins,
    destinations: values.destinations,
    returnOrigins: values.returnOrigins,
    returnDestinations: ownLanding(values.returnDestinations, values.origins),
    earliestDeparture: values.windowStart ?? "",
    latestReturn: values.windowEnd ?? "",
    minStayDays: values.minDays,
    maxStayDays: values.maxDays,
    checkIntervalMinutes: values.intervalMinutes,
    sources: values.sources,
    maxStops: values.maxStops,
    maxTravelMinutes: values.maxTravelMinutes,
    departureWeekdays: values.departureWeekdays,
    returnWeekdays: values.returnWeekdays,
    passengers: values.passengers ?? 1,
    ...values.notify,
  } satisfies Schemas["NewTrip"];
}

/** Whether a read failed because the trip does not exist (or is not yours). */
export function isNotFound(error: unknown): boolean {
  return error instanceof ApiError && error.status === 404;
}
