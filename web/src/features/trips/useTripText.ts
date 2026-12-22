import { useTranslations } from "use-intl";
import type { Schemas } from "../../api";
import { useFormat } from "../../app/i18n/useFormat";
import { dayToDate } from "../../lib/dates";
import type { Trip } from "./trips";

type TripRoute = Pick<
  Trip,
  | "tripType"
  | "origins"
  | "destinations"
  | "returnOrigins"
  | "returnDestinations"
>;
type TripWindow = Pick<Trip, "tripType" | "earliestDeparture" | "latestReturn">;

const SHORT_DAY: Intl.DateTimeFormatOptions = {
  weekday: "short",
  day: "numeric",
  month: "short",
};
const WINDOW_DAY: Intl.DateTimeFormatOptions = { dateStyle: "medium" };

/** The phrases every trip screen shows, in the active language. */
export function useTripText() {
  const t = useTranslations("trips");
  const format = useFormat();
  /** "MXP, LIN and BGY to FNC" */
  const route = (origins: readonly string[], destinations: readonly string[]) =>
    t("route", {
      origins: format.list(origins),
      destinations: format.list(destinations),
    });
  const window = (start: string, end: string) =>
    format.dateRange(dayToDate(start), dayToDate(end), WINDOW_DAY);
  return {
    /**
     * A trip's way out, and an open jaw's way back: "MXP, LIN and BGY to
     * LIS, back from OPO", with where it lands when not where it started.
     */
    tripRoute: (trip: TripRoute) => {
      const out = route(trip.origins, trip.destinations);
      if (trip.tripType !== "open_jaw") return out;
      const landing = trip.returnDestinations;
      const home =
        landing.length === 0 ||
        (landing.length === trip.origins.length &&
          landing.every((code) => trip.origins.includes(code)));
      return t(home ? "routeBack" : "routeBackTo", {
        route: out,
        from: format.list(trip.returnOrigins),
        to: format.list(landing),
      });
    },
    /** "5 to 7 days", or "7 days" when both are the same; null for a one-way. */
    length: (minDays: number | null, maxDays: number | null) =>
      minDays === null || maxDays === null
        ? null
        : minDays === maxDays
          ? t("days", { count: minDays })
          : t("daysRange", { min: minDays, max: maxDays }),
    /**
     * A trip's window, "Jan 1 – Mar 28, 2027" as the locale writes ranges;
     * a one-way says it is one, and that these are the days to leave.
     */
    window: (trip: TripWindow) => {
      const days = window(trip.earliestDeparture, trip.latestReturn);
      return trip.tripType === "one_way" ? t("oneWay", { window: days }) : days;
    },
    /** A flight's dates with weekdays, "Thu, Jan 28 – Thu, Feb 4"; one date for a one-way. */
    dates: (departure: string, back: string | null) =>
      back === null
        ? format.date(dayToDate(departure), SHORT_DAY)
        : format.dateRange(dayToDate(departure), dayToDate(back), SHORT_DAY),
    stops: (count: number) => t("stops", { count }),
    /**
     * What the party pays, "per person, about €184 for 2", or without
     * "per person" when `short`; null for one passenger. Every total is an
     * estimate: most sources price one adult, and an option does not say
     * whether SerpApi priced it for the whole party.
     */
    party: (price: Schemas["Money"], passengers: number, short = false) =>
      passengers > 1
        ? t(short ? "partyShort" : "party", {
            total: format.price(price.amount * passengers, price.currency),
            count: passengers,
          })
        : null,
    /** Facts side by side, "7 days · MXP to FNC · Direct". */
    details: (parts: readonly (string | null)[]) =>
      parts.filter((part) => part !== null && part !== "").join(" · "),
  };
}
