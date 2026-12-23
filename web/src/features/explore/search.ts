import type { Schemas } from "../../api";
import { addDays, daysBetween } from "../../lib/dates";
import { minorPerMajor } from "../../lib/format";
import type { TripFormValues } from "../trips/form";

/** What Explore searches for, as the address holds it. */
export interface ExploreSearch {
  /** IATA codes, in the order they were picked. */
  origins: string[];
  /** The month to leave in, `2027-02`. */
  month: string;
  minDays: number;
  maxDays: number;
  /** In whole units of the server's currency; null for any price. */
  maxPrice: number | null;
  direct: boolean;
}

/** The server's limits Explore checks the address against, from GET /api/server. */
export type ExploreLimits = Pick<
  Schemas["ServerInfo"],
  "maxAirportPairs" | "maxDaysAhead" | "maxStayDays"
>;

/** The search parts the address holds, and whether some of it was unreadable. */
export interface AddressSearch {
  values: Partial<ExploreSearch>;
  /** A part was there but could not be used: it falls back to the default. */
  bad: boolean;
}

const STAY = { minDays: 5, maxDays: 7 };
const AIRPORT = /^[A-Z]{3}$/;
const WHOLE = /^[1-9]\d{0,8}$/;

/** The month after `month`: `2027-12` gives `2028-01`. */
export function nextMonth(month: string): string {
  const [year = NaN, index = NaN] = month.split("-").map(Number);
  return new Date(Date.UTC(year, index, 1)).toISOString().slice(0, 7);
}

/**
 * The months Explore can search on `today` (UTC, ISO), as the server rules
 * them: this one, not over yet, to the last that starts within the server's
 * days ahead.
 */
export function monthChoices(today: string, limits: ExploreLimits): string[] {
  const months: string[] = [];
  for (
    let month = today.slice(0, 7);
    daysBetween(today, `${month}-01`) <= limits.maxDaysAhead;
    month = nextMonth(month)
  )
    months.push(month);
  return months;
}

/**
 * The start without typing anything: the airports of the most recent trip
 * (none without trips), next month, 5 to 7 days, any price, any stops.
 */
export function defaultSearch(
  trips: readonly Pick<Schemas["Trip"], "origins" | "createdAt">[],
  today: string,
): ExploreSearch {
  const latest = trips.reduce<(typeof trips)[number] | null>(
    (found, trip) =>
      found === null || trip.createdAt > found.createdAt ? trip : found,
    null,
  );
  return {
    origins: latest ? [...latest.origins] : [],
    month: nextMonth(today.slice(0, 7)),
    ...STAY,
    maxPrice: null,
    direct: false,
  };
}

function readOrigins(value: string, limits: ExploreLimits) {
  // Empty: the person removed every airport.
  if (value === "") return [];
  const codes = [...new Set(value.toUpperCase().split(","))];
  const fits = codes.length <= limits.maxAirportPairs;
  return fits && codes.every((code) => AIRPORT.test(code)) ? codes : null;
}

function readStay(value: string, limits: ExploreLimits) {
  const [min = "", max = min, ...rest] = value.split("-");
  if (rest.length > 0 || !WHOLE.test(min) || !WHOLE.test(max)) return null;
  const [minDays, maxDays] = [Number(min), Number(max)];
  return minDays <= maxDays && maxDays <= limits.maxStayDays
    ? { minDays, maxDays }
    : null;
}

/**
 * The search in the address (`?from=MXP,LIN&month=2027-02&stay=5-7&price=150&direct=1`).
 * A part that is missing is left to the defaults, and so is one that cannot
 * be used, which is reported: a month that is over is one of those. Only the
 * month that has just ended becomes the current one, as the page may have
 * been open since.
 */
export function readSearch(
  params: URLSearchParams,
  today: string,
  limits: ExploreLimits,
): AddressSearch {
  const values: Partial<ExploreSearch> = {};
  let bad = false;
  const read = (
    name: string,
    parse: (value: string) => Partial<ExploreSearch> | null,
  ) => {
    const value = params.get(name);
    if (value === null) return;
    const parsed = parse(value);
    if (parsed === null) bad = true;
    else Object.assign(values, parsed);
  };
  read("from", (value) => {
    const origins = readOrigins(value, limits);
    return origins && { origins };
  });
  read("month", (value) => {
    const current = today.slice(0, 7);
    const ended = addDays(`${current}-01`, -1).slice(0, 7);
    const month = value === ended ? current : value;
    return monthChoices(today, limits).includes(month) ? { month } : null;
  });
  read("stay", (value) => readStay(value, limits));
  read("price", (value) =>
    WHOLE.test(value) ? { maxPrice: Number(value) } : null,
  );
  read("direct", (value) => (value === "1" ? { direct: true } : null));
  return { values, bad };
}

/** The address of a search: every part, so a bookmark keeps meaning the same. */
export function writeSearch(search: ExploreSearch): URLSearchParams {
  const params = new URLSearchParams({
    from: search.origins.join(","),
    month: search.month,
    stay: `${String(search.minDays)}-${String(search.maxDays)}`,
  });
  if (search.maxPrice !== null) params.set("price", String(search.maxPrice));
  if (search.direct) params.set("direct", "1");
  return params;
}

/**
 * Number field changes not searched yet, and the address (its query) they
 * were made over. They are written to the address once they settle, as
 * one new history entry: a burst of steps (an arrow held, digits typed)
 * is one search, and every later change is another.
 */
export interface Draft {
  address: string;
  values: Partial<ExploreSearch>;
}

/**
 * The changes of `draft` still to search at `address`: none once the
 * address changed, by their own search or from elsewhere (back, forward,
 * a link).
 */
export const pending = (draft: Draft, address: string) =>
  draft.address === address ? draft.values : {};

/** `draft` with `more` changes made at `address`. */
export const addToDraft = (
  draft: Draft,
  address: string,
  more: Partial<ExploreSearch>,
): Draft => ({ address, values: { ...pending(draft, address), ...more } });

/** The query of GET /api/explore; the price in minor units of `currency`. */
export function exploreParams(search: ExploreSearch, currency: string) {
  return {
    origins: search.origins.join(","),
    month: search.month,
    minStayDays: search.minDays,
    maxStayDays: search.maxDays,
    ...(search.maxPrice !== null && {
      maxPrice: search.maxPrice * minorPerMajor(currency),
    }),
    ...(search.direct && { direct: true }),
  };
}

/**
 * The stay after one of its fields changed. An emptied field keeps its
 * value; the other one follows when they would cross.
 */
export function changeStay(
  search: Pick<ExploreSearch, "minDays" | "maxDays">,
  min: number | null,
  max: number | null,
): Pick<ExploreSearch, "minDays" | "maxDays"> {
  const minDays = min ?? search.minDays;
  const maxDays = max ?? search.maxDays;
  return minDays !== search.minDays
    ? { minDays, maxDays: Math.max(minDays, maxDays) }
    : { minDays: Math.min(minDays, maxDays), maxDays };
}

/**
 * The Add trip form's starting values for a destination found by `search`:
 * its airports, a window from the month's first day (or today) to the
 * last return of the month's last departure, the stay, direct only as no
 * stops.
 */
export function tripValues(
  destination: string,
  search: ExploreSearch,
  today: string,
): Partial<TripFormValues> & { windowStart: string; windowEnd: string } {
  const first = `${search.month}-01`;
  const last = addDays(`${nextMonth(search.month)}-01`, -1);
  return {
    origins: search.origins,
    destinations: [destination],
    windowStart: first < today ? today : first,
    windowEnd: addDays(last, search.maxDays),
    minDays: search.minDays,
    maxDays: search.maxDays,
    maxStops: search.direct ? 0 : null,
  };
}
