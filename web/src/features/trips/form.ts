import type { Schemas } from "../../api";
import { addDays, daysBetween } from "../../lib/dates";
import { checkFilters, type TripFilters } from "./filters";
import type { NotifyChoices } from "./notify";

/** The server's limits for a trip, from GET /api/server. */
export type TripLimits = Pick<
  Schemas["ServerInfo"],
  | "maxAirportPairs"
  | "maxWindowDays"
  | "maxStayDays"
  | "maxNameLength"
  | "maxDaysAhead"
  | "stopChoices"
  | "minTravelMinutes"
  | "maxTravelMinutes"
  | "maxPassengers"
>;

/** What the trip form holds while it is filled in. Days are ISO strings. */
export interface TripFormValues extends TripFilters {
  name: string;
  origins: string[];
  destinations: string[];
  windowStart: string | null;
  windowEnd: string | null;
  minDays: number | null;
  maxDays: number | null;
  /** Minutes between checks, null for the server default. */
  intervalMinutes: number | null;
  /** The price sources to ask, null for the server default. */
  sources: Schemas["Source"][] | null;
  /**
   * What the trip sends. Null for a new trip whose account defaults did not
   * load: left out of the request, the server applies them.
   */
  notify: NotifyChoices | null;
}

export type TripField =
  | "name"
  | "origins"
  | "destinations"
  | "window"
  | "minDays"
  | "maxDays"
  | "interval"
  | "sources"
  | "stops"
  | "travel"
  | "weekdays"
  | "passengers";

/**
 * Rules of the settings screens, and of the trip types this form does not
 * offer yet: a trip's answer never names them.
 */
const SETTINGS_RULES = [
  "too_many_urls",
  "not_an_apprise_url",
  "scheme_not_allowed",
  "unknown_airline",
  "not_for_trip_type",
  "no_price_source",
] as const;

/** The server's rule codes, so both sides say the same thing the same way. */
export type TripProblem = Exclude<
  Schemas["Rule"],
  (typeof SETTINGS_RULES)[number]
>;

function isTripProblem(code: Schemas["Rule"]): code is TripProblem {
  return !(SETTINGS_RULES as readonly string[]).includes(code);
}
export type TripProblems = Partial<Record<TripField, TripProblem>>;

export const emptyTripForm: TripFormValues = {
  name: "",
  origins: [],
  destinations: [],
  windowStart: null,
  windowEnd: null,
  minDays: null,
  maxDays: null,
  intervalMinutes: null,
  sources: null,
  maxStops: null,
  maxTravelMinutes: null,
  departureWeekdays: [],
  returnWeekdays: [],
  passengers: 1,
  notify: null,
};

/** A new trip's form: empty, with the account's defaults when they loaded. */
export const newTripForm = (defaults?: NotifyChoices): TripFormValues => ({
  ...emptyTripForm,
  notify: defaults
    ? {
        newLowAlerts: defaults.newLowAlerts,
        weeklyDigest: defaults.weeklyDigest,
      }
    : null,
});

/**
 * Navigation state that opens Add trip with some fields filled in, as
 * Explore does, and where its Cancel goes back to.
 */
export interface TripStart {
  trip: Partial<TripFormValues>;
  cancelTo: string;
}

/** The start a navigation asked for, or null. */
export const tripStart = (state: unknown): TripStart | null =>
  typeof state === "object" && state !== null && "trip" in state
    ? (state as TripStart)
    : null;

function checkDestinations(
  { origins, destinations }: TripFormValues,
  limits: TripLimits,
): TripProblem | null {
  if (destinations.length === 0) return "required";
  if (destinations.some((code) => origins.includes(code))) return "overlap";
  return origins.length * destinations.length > limits.maxAirportPairs
    ? "too_many"
    : null;
}

function checkStay(days: number | null, max: number): TripProblem | null {
  if (days === null || Number.isNaN(days)) return "required";
  return days < 1 || days > max ? "out_of_range" : null;
}

/** A new search must still have a trip that leaves today or later, and start soon enough. */
function checkWindow(
  { windowStart: start, windowEnd: end, minDays }: TripFormValues,
  today: string,
  limits: TripLimits,
  newSearch: boolean,
): TripProblem | null {
  if (!start || !end) return "required";
  const days = daysBetween(start, end);
  if (days < 1) return "return_before_departure";
  if (days > limits.maxWindowDays) return "window_too_long";
  if (!newSearch) return null;
  if (minDays !== null && addDays(end, -minDays) < today) return "in_the_past";
  return daysBetween(today, start) > limits.maxDaysAhead
    ? "too_far_ahead"
    : null;
}

function checkMaxDays(
  { minDays, maxDays }: TripFormValues,
  limits: TripLimits,
): TripProblem | null {
  const problem = checkStay(maxDays, limits.maxStayDays);
  if (problem || minDays === null || maxDays === null) return problem;
  return maxDays < minDays ? "shorter_than_min" : null;
}

function checkMinDays(
  { minDays, windowStart, windowEnd }: TripFormValues,
  limits: TripLimits,
): TripProblem | null {
  const problem = checkStay(minDays, limits.maxStayDays);
  if (problem || minDays === null || !windowStart || !windowEnd) return problem;
  const days = daysBetween(windowStart, windowEnd);
  return days >= 1 && minDays > days ? "stay_longer_than_window" : null;
}

/** The filters: part of the search, so a change starts it over. */
const FILTER_FIELDS: TripField[] = ["stops", "travel", "weekdays"];

const SEARCH_FIELDS: TripField[] = [
  "origins",
  "destinations",
  "window",
  "minDays",
  "maxDays",
  ...FILTER_FIELDS,
];

/** Whether an edit changes the filters, so saving starts the search over. */
export const changesFilters = (values: TripFormValues, saved: TripFormValues) =>
  FILTER_FIELDS.some((field) => !sameField(field, values, saved));

/**
 * Every problem of the form, by field, with the server's rules and codes.
 * `today` is the UTC day (the server's), ISO; `saved` is the trip before an edit: only a
 * new search must be timely, so an old trip can still be renamed.
 */
export function checkTripForm(
  values: TripFormValues,
  today: string,
  limits: TripLimits,
  saved?: TripFormValues,
): TripProblems {
  const newSearch =
    !saved || SEARCH_FIELDS.some((field) => !sameField(field, values, saved));
  const nameLength = Array.from(values.name.trim()).length;
  const found: [TripField, TripProblem | null][] = [
    ["name", nameLength > limits.maxNameLength ? "too_long" : null],
    ["origins", values.origins.length === 0 ? "required" : null],
    ["destinations", checkDestinations(values, limits)],
    ["window", checkWindow(values, today, limits, newSearch)],
    ["minDays", checkMinDays(values, limits)],
    ["maxDays", checkMaxDays(values, limits)],
    ["sources", values.sources?.length === 0 ? "required" : null],
    ...checkFilters(values, limits),
  ];
  const problems: TripProblems = {};
  for (const [field, problem] of found) if (problem) problems[field] = problem;
  return problems;
}

const FIELD_KEYS: Record<TripField, (keyof TripFormValues)[]> = {
  name: ["name"],
  origins: ["origins"],
  destinations: ["destinations"],
  window: ["windowStart", "windowEnd"],
  minDays: ["minDays"],
  maxDays: ["maxDays"],
  interval: ["intervalMinutes"],
  sources: ["sources"],
  stops: ["maxStops"],
  travel: ["maxTravelMinutes"],
  weekdays: ["departureWeekdays", "returnWeekdays"],
  passengers: ["passengers"],
};

/** Airports, sources and weekdays are sets here: their order means nothing. */
const comparable = (value: TripFormValues[keyof TripFormValues]) =>
  JSON.stringify(Array.isArray(value) ? value.toSorted() : value);

/** Whether a field holds the same in both, for example since it was sent. */
export function sameField(
  field: TripField,
  a: TripFormValues,
  b: TripFormValues,
): boolean {
  return FIELD_KEYS[field].every(
    (key) => comparable(a[key]) === comparable(b[key]),
  );
}

/** The fields of the server's rules that this form shows. */
const FORM_FIELD: Partial<Record<Schemas["Field"], TripField>> = {
  origins: "origins",
  destinations: "destinations",
  earliestDeparture: "window",
  latestReturn: "window",
  minStayDays: "minDays",
  maxStayDays: "maxDays",
  name: "name",
  checkIntervalMinutes: "interval",
  maxStops: "stops",
  maxTravelMinutes: "travel",
  passengers: "passengers",
};

/** The rules a 422 names, on the form's fields (the first one per field). */
export function serverProblems(
  violations: readonly Schemas["Violation"][],
): TripProblems {
  const problems: TripProblems = {};
  for (const { field, code } of violations) {
    const formField = FORM_FIELD[field];
    if (formField !== undefined && isTripProblem(code))
      problems[formField] ??= code;
  }
  return problems;
}
