import { ApiError, type Schemas } from "../../api";
import type { TripFormValues } from "./form";

export type Trip = Schemas["Trip"];
export type TripDetail = Schemas["TripDetail"];
export type PriceOption = Schemas["PriceOption"];

/** Where a trip stands, as the screens show it. */
export type TripStatus =
  "checking" | "paused" | "failed" | "noPrices" | "ok" | "over";

/**
 * A due check counts as running: the checker takes due trips one by one. A
 * trip that is over (no departure can still happen) is only that.
 */
export function tripStatus(trip: Trip, now: number): TripStatus {
  if (trip.status === "over") return "over";
  if (trip.paused) return "paused";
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

export function toFormValues(trip: Trip): TripFormValues {
  return {
    name: trip.name ?? "",
    origins: trip.origins,
    destinations: trip.destinations,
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
 * The request body for checked form values: a new trip, or all of an edited
 * one. A filter is cleared with null, or an empty list of days.
 */
export function toNewTrip(values: TripFormValues): Schemas["NewTrip"] {
  return {
    name: values.name.trim() || null,
    origins: values.origins,
    destinations: values.destinations,
    earliestDeparture: values.windowStart ?? "",
    latestReturn: values.windowEnd ?? "",
    minStayDays: values.minDays ?? 0,
    maxStayDays: values.maxDays ?? 0,
    checkIntervalMinutes: values.intervalMinutes,
    sources: values.sources,
    maxStops: values.maxStops,
    maxTravelMinutes: values.maxTravelMinutes,
    departureWeekdays: values.departureWeekdays,
    returnWeekdays: values.returnWeekdays,
    passengers: values.passengers ?? 1,
    ...values.notify,
  };
}

/** Whether a read failed because the trip does not exist (or is not yours). */
export function isNotFound(error: unknown): boolean {
  return error instanceof ApiError && error.status === 404;
}
