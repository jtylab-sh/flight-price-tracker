import { useTranslations } from "use-intl";
import type { TripField, TripLimits, TripProblem } from "./form";

const AIRPORT_FIELDS: TripField[] = ["origins", "destinations"];

/** The words for a problem of a trip field, in the active language; null for none. */
export function useTripProblemText(limits: TripLimits | undefined) {
  const t = useTranslations("tripForm.problems");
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
        return t(problem, { max: limits?.maxAirportPairs ?? 0 });
      case "too_long":
        return t(problem, { max: limits?.maxNameLength ?? 0 });
      case "window_too_long":
        return t(problem, { max: limits?.maxWindowDays ?? 0 });
      case "out_of_range":
        return t(problem, { max: limits?.maxStayDays ?? 0 });
      case "too_far_ahead":
        return t(problem, { max: limits?.maxDaysAhead ?? 0 });
      default:
        return t(problem);
    }
  };
}
