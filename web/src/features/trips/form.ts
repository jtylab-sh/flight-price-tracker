import type { Schemas } from "../../api";
import { checkFilters, type TripFilters } from "./filters";
import {
  checkMaxDays,
  checkMinDays,
  checkReturnDestinations,
  checkReturnOrigins,
  checkWindow,
  forType,
} from "./tripTypes";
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

export type TripType = Schemas["TripType"];

/** What the trip form holds while it is filled in. Days are ISO strings. */
export interface TripFormValues extends TripFilters {
  name: string;
  tripType: TripType;
  origins: string[];
  destinations: string[];
  /** An open jaw's way back: where it leaves from. */
  returnOrigins: string[];
  /** Where an open jaw's way back lands; empty for the origins. */
  returnDestinations: string[];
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
  | "tripType"
  | "origins"
  | "destinations"
  | "returnOrigins"
  | "returnDestinations"
  | "window"
  | "minDays"
  | "maxDays"
  | "interval"
  | "sources"
  | "stops"
  | "travel"
  | "weekdays"
  | "passengers";

/** Rules of the settings screens and accounts: a trip's answer never names them. */
const SETTINGS_RULES = [
  "too_many_urls",
  "not_an_apprise_url",
  "scheme_not_allowed",
  "unknown_airline",
  "not_allowed_characters",
  "punctuation_at_ends",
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
  tripType: "round_trip",
  origins: [],
  destinations: [],
  returnOrigins: [],
  returnDestinations: [],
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

/** The filters: part of the search, so a change starts it over. */
const FILTER_FIELDS: TripField[] = ["stops", "travel", "weekdays"];

const SEARCH_FIELDS: TripField[] = [
  "tripType",
  "origins",
  "destinations",
  "returnOrigins",
  "returnDestinations",
  "window",
  "minDays",
  "maxDays",
  ...FILTER_FIELDS,
];

/** Whether an edit changes the filters, so saving starts the search over. */
export const changesFilters = (values: TripFormValues, saved: TripFormValues) =>
  FILTER_FIELDS.some(
    (field) => !sameField(field, forType(values), forType(saved)),
  );

/**
 * Every problem of the form, by field, with the server's rules and codes.
 * `today` is the UTC day (the server's), ISO; `saved` is the trip before an edit: only a
 * new search must be timely, so an old trip can still be renamed.
 */
export function checkTripForm(
  form: TripFormValues,
  today: string,
  limits: TripLimits,
  saved?: TripFormValues,
): TripProblems {
  const values = forType(form);
  const newSearch =
    !saved ||
    SEARCH_FIELDS.some((field) => !sameField(field, values, forType(saved)));
  const nameLength = Array.from(values.name.trim()).length;
  const found: [TripField, TripProblem | null][] = [
    ["name", nameLength > limits.maxNameLength ? "too_long" : null],
    ["origins", values.origins.length === 0 ? "required" : null],
    ["destinations", checkDestinations(values, limits)],
    ["returnOrigins", checkReturnOrigins(values, limits)],
    ["returnDestinations", checkReturnDestinations(values)],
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

/** Where the values keep the fields they do not hold under the same name. */
const FIELD_KEYS: Record<
  Exclude<TripField, keyof TripFormValues>,
  (keyof TripFormValues)[]
> = {
  window: ["windowStart", "windowEnd"],
  interval: ["intervalMinutes"],
  stops: ["maxStops"],
  travel: ["maxTravelMinutes"],
  weekdays: ["departureWeekdays", "returnWeekdays"],
};

const isKey = (field: TripField): field is TripField & keyof TripFormValues =>
  !(field in FIELD_KEYS);

/** Airports, sources and weekdays are sets here: their order means nothing. */
const comparable = (value: unknown) =>
  JSON.stringify(Array.isArray(value) ? value.toSorted() : value);

export const sameValue = (a: unknown, b: unknown) =>
  comparable(a) === comparable(b);

/** Whether a field holds the same in both, for example since it was sent. */
export function sameField(
  field: TripField,
  a: TripFormValues,
  b: TripFormValues,
): boolean {
  const keys = isKey(field) ? [field] : FIELD_KEYS[field];
  return keys.every((key) => sameValue(a[key], b[key]));
}

/** The fields of the server's rules that this form shows. */
const FORM_FIELD: Partial<Record<Schemas["Field"], TripField>> = {
  tripType: "tripType",
  origins: "origins",
  destinations: "destinations",
  returnOrigins: "returnOrigins",
  returnDestinations: "returnDestinations",
  earliestDeparture: "window",
  latestReturn: "window",
  minStayDays: "minDays",
  maxStayDays: "maxDays",
  name: "name",
  checkIntervalMinutes: "interval",
  maxStops: "stops",
  maxTravelMinutes: "travel",
  departureWeekdays: "weekdays",
  returnWeekdays: "weekdays",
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
