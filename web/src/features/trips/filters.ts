import type { Schemas } from "../../api";
import {
  capitalize,
  formatDuration,
  formatList,
  formatWeekday,
} from "../../lib/format";
import type { TripField, TripLimits, TripProblem } from "./form";

export type Weekday = Schemas["Weekday"];

/** Every day this build knows, Monday first, as the API names them. */
export const WEEKDAYS: readonly Weekday[] = [
  "monday",
  "tuesday",
  "wednesday",
  "thursday",
  "friday",
  "saturday",
  "sunday",
];

/** Monday = 0; -1 for a day a newer server may send that this build does not know. */
export const weekdayIndex = (day: string) =>
  (WEEKDAYS as readonly string[]).indexOf(day);

/**
 * The days in the order the language's week runs, as the date range calendar
 * shows them: Sunday first in English, Monday first in Italian.
 */
export function localWeek(locale: string): Weekday[] {
  const first = locale === "en" ? 6 : 0;
  return [...WEEKDAYS.slice(first), ...WEEKDAYS.slice(0, first)];
}

/** What a trip limits, from its form or from the server. */
export type TripFilters = Pick<
  Schemas["Trip"],
  "maxStops" | "maxTravelMinutes" | "departureWeekdays" | "returnWeekdays"
> & {
  /** Null while the form's field is empty. */
  passengers: number | null;
};

/** The days of a filter in the locale's week order; known days first. */
export type DayList = (Weekday | "other")[];

/** One phrase of the summary of a trip's filters. */
export type FilterPart =
  | { key: "stops"; count: number }
  | { key: "travel"; minutes: number }
  | { key: "leave" | "back"; days: DayList }
  | { key: "passengers"; count: number };

/** Some days, in week order; null when they mean any day (none, or all seven). */
function dayList(
  days: readonly string[],
  week: readonly Weekday[],
): DayList | null {
  const known = week.filter((day) => days.includes(day));
  if (days.length === 0 || known.length === WEEKDAYS.length) return null;
  const unknown = days.some((day) => weekdayIndex(day) < 0);
  return unknown ? [...known, "other"] : known;
}

/**
 * What a trip's filters say, in the order the summary line reads: "Direct
 * only, up to 6 h, leave Fri or Sat, 2 passengers". Empty when the trip
 * limits nothing and travels alone.
 */
export function filterParts(
  filters: TripFilters,
  locale: string,
): FilterPart[] {
  const week = localWeek(locale);
  const leave = dayList(filters.departureWeekdays, week);
  const back = dayList(filters.returnWeekdays, week);
  const parts: (FilterPart | null)[] = [
    filters.maxStops === null
      ? null
      : { key: "stops", count: filters.maxStops },
    filters.maxTravelMinutes === null
      ? null
      : { key: "travel", minutes: filters.maxTravelMinutes },
    leave && { key: "leave", days: leave },
    back && { key: "back", days: back },
    (filters.passengers ?? 1) > 1
      ? { key: "passengers", count: filters.passengers ?? 1 }
      : null,
  ];
  return parts.filter((part) => part !== null);
}

/** The summary's messages (`filters.summary`), from use-intl. */
export type SummaryText = (
  key: FilterPart["key"] | "otherDay",
  values?: Record<string, string | number>,
) => string;

/**
 * The summary line of a trip's filters, "Direct only, up to 6 hr, leave
 * Fri or Sat, 2 passengers"; null for a trip that limits nothing and
 * travels alone. A day this build does not know gets a neutral word.
 */
export function filterSummary(
  filters: TripFilters,
  locale: string,
  t: SummaryText,
): string | null {
  const days = (list: DayList) =>
    formatList(
      locale,
      list.map((day) =>
        day === "other"
          ? t("otherDay")
          : formatWeekday(locale, weekdayIndex(day)),
      ),
      "disjunction",
    );
  const parts = filterParts(filters, locale).map((part) => {
    switch (part.key) {
      case "travel":
        return t("travel", { duration: formatDuration(locale, part.minutes) });
      case "leave":
      case "back":
        return t(part.key, { days: days(part.days) });
      default:
        return t(part.key, { count: part.count });
    }
  });
  if (parts.length === 0) return null;
  // Commas only: a list's "and" before the last part would read "... or
  // Fri and 2 passengers".
  return capitalize(locale, parts.join(", "));
}

const within = (value: number, least: number, most: number) =>
  value >= least && value <= most;

/** The problems of the filter fields, by the server's rules. */
export function checkFilters(
  { maxStops, maxTravelMinutes: travel, passengers }: TripFilters,
  limits: TripLimits,
): [TripField, TripProblem | null][] {
  const { minTravelMinutes, maxTravelMinutes, maxPassengers } = limits;
  const stopsOk = maxStops === null || limits.stopChoices.includes(maxStops);
  const travelOk =
    travel === null || within(travel, minTravelMinutes, maxTravelMinutes);
  return [
    ["stops", stopsOk ? null : "not_a_choice"],
    ["travel", travelOk ? null : "out_of_range"],
    [
      "passengers",
      passengers === null
        ? "required"
        : within(passengers, 1, maxPassengers)
          ? null
          : "out_of_range",
    ],
  ];
}
