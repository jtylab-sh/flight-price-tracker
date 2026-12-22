import { useTranslations } from "use-intl";
import type { TripField, TripLimits, TripProblem } from "./form";

const AIRPORT_FIELDS: TripField[] = [
  "origins",
  "destinations",
  "returnOrigins",
  "returnDestinations",
];

/** The words for a problem of a trip field, in the active language; null for none. */
export function useTripProblemText(limits: TripLimits | undefined) {
  const t = useTranslations("tripForm.problems");
  const outOfRange = (field: TripField) => {
    if (field === "travel")
      return t("travelOutOfRange", {
        min: (limits?.minTravelMinutes ?? 0) / 60,
        max: (limits?.maxTravelMinutes ?? 0) / 60,
      });
    if (field === "passengers")
      return t("passengersOutOfRange", { max: limits?.maxPassengers ?? 0 });
    return t("out_of_range", { max: limits?.maxStayDays ?? 0 });
  };
  return (
    field: TripField,
    problem: TripProblem | undefined,
  ): string | null => {
    if (problem === undefined) return null;
    switch (problem) {
      case "required":
        if (field === "sources") return t("requiredSource");
        return AIRPORT_FIELDS.includes(field)
          ? t("requiredAirport")
          : t("required");
      case "too_many":
        return t(field === "returnOrigins" ? "tooManyBothWays" : problem, {
          max: limits?.maxAirportPairs ?? 0,
        });
      case "overlap":
        if (field === "returnOrigins") return t("overlapBackFrom");
        return field === "returnDestinations" ? t("overlapBackTo") : t(problem);
      case "too_long":
        return t(problem, { max: limits?.maxNameLength ?? 0 });
      case "window_too_long":
        return t(problem, { max: limits?.maxWindowDays ?? 0 });
      case "out_of_range":
        return outOfRange(field);
      case "not_a_choice":
        return field === "stops" ? t("stopsNotAChoice") : t(problem);
      case "too_far_ahead":
        return t(problem, { max: limits?.maxDaysAhead ?? 0 });
      default:
        return t(problem);
    }
  };
}
