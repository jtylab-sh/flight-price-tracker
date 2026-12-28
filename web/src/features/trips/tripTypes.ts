// The rules that depend on the trip's type, as the server's
// `validate/by_type.rs` has them: an open jaw's way back, the window and
// the stay range.
import { addDays, daysBetween } from "../../lib/dates";
import type { TripFormValues, TripLimits, TripProblem } from "./form";

/**
 * The values as their type takes them: a one-way has no stay or return
 * days, only an open jaw has return airports. The form keeps the rest, so
 * switching back brings it back, but never checks or sends it.
 */
export function forType(values: TripFormValues): TripFormValues {
  const oneWay = values.tripType === "one_way";
  const openJaw = values.tripType === "open_jaw";
  return {
    ...values,
    minDays: oneWay ? null : values.minDays,
    maxDays: oneWay ? null : values.maxDays,
    returnWeekdays: oneWay ? [] : values.returnWeekdays,
    returnOrigins: openJaw ? values.returnOrigins : [],
    returnDestinations: openJaw ? values.returnDestinations : [],
  };
}

/** Where an open jaw's way back lands: its own airports, else the origins. */
export const backTo = (
  values: Pick<TripFormValues, "origins" | "returnDestinations">,
) =>
  values.returnDestinations.length > 0
    ? values.returnDestinations
    : values.origins;

const overlaps = (a: readonly string[], b: readonly string[]) =>
  a.some((code) => b.includes(code));

export function checkReturnOrigins(
  values: TripFormValues,
  limits: TripLimits,
): TripProblem | null {
  const { origins, destinations, returnOrigins } = values;
  if (values.tripType !== "open_jaw") return null;
  if (returnOrigins.length === 0) return "required";
  if (overlaps(returnOrigins, origins)) return "overlap";
  const pairs =
    origins.length * destinations.length +
    returnOrigins.length * backTo(values).length;
  return pairs > limits.maxAirportPairs ? "too_many" : null;
}

export function checkReturnDestinations(
  values: TripFormValues,
): TripProblem | null {
  if (values.tripType !== "open_jaw") return null;
  const landing = backTo(values);
  return overlaps(landing, values.returnOrigins) ||
    overlaps(landing, values.destinations)
    ? "overlap"
    : null;
}

function checkStay(days: number | null, max: number): TripProblem | null {
  if (days === null || Number.isNaN(days)) return "required";
  return days < 1 || days > max ? "out_of_range" : null;
}

/** A new search must still have a trip that leaves today or later, and start soon enough. */
export function checkWindow(
  { windowStart: start, windowEnd: end, minDays, tripType }: TripFormValues,
  today: string,
  limits: TripLimits,
  newSearch: boolean,
): TripProblem | null {
  if (!start || !end) return "required";
  // A one-way may leave on a single day; it has no stay to fit.
  const oneWay = tripType === "one_way";
  const days = daysBetween(start, end);
  if (days < (oneWay ? 0 : 1)) return "return_before_departure";
  if (days > limits.maxWindowDays) return "window_too_long";
  if (!newSearch) return null;
  const stay = oneWay ? 0 : minDays;
  if (stay !== null && addDays(end, -stay) < today) return "in_the_past";
  return daysBetween(today, start) > limits.maxDaysAhead
    ? "too_far_ahead"
    : null;
}

export function checkMaxDays(
  { minDays, maxDays, tripType }: TripFormValues,
  limits: TripLimits,
): TripProblem | null {
  if (tripType === "one_way") return null;
  const problem = checkStay(maxDays, limits.maxStayDays);
  if (problem || minDays === null || maxDays === null) return problem;
  return maxDays < minDays ? "shorter_than_min" : null;
}

export function checkMinDays(
  { minDays, windowStart, windowEnd, tripType }: TripFormValues,
  limits: TripLimits,
): TripProblem | null {
  if (tripType === "one_way") return null;
  const problem = checkStay(minDays, limits.maxStayDays);
  if (problem || minDays === null || !windowStart || !windowEnd) return problem;
  const days = daysBetween(windowStart, windowEnd);
  return days >= 1 && minDays > days ? "stay_longer_than_window" : null;
}
