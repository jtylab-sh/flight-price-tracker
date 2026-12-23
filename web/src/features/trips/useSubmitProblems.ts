import { useTranslations } from "use-intl";
import { ApiError, isUnanswered } from "../../api";
import { serverProblems, type TripField, type TripLimits } from "./form";
import { useTripProblemText } from "./useTripProblemText";

interface SubmitProblems {
  /** The server's word on a field, shown next to it. */
  fieldErrors: Partial<Record<TripField, string>>;
  /** Anything else, shown above the buttons. */
  formError: string | null;
}

const FIELDS_WITH_ERRORS: TripField[] = [
  "name",
  "tripType",
  "origins",
  "destinations",
  "returnOrigins",
  "returnDestinations",
  "window",
  "minDays",
  "maxDays",
  "travel",
  "passengers",
];

/** What to tell the user about a trip the server would not save. */
export function useSubmitProblems(
  error: Error | null,
  limits: (TripLimits & { maxTrips: number }) | undefined,
): SubmitProblems {
  const t = useTranslations("tripForm.problems");
  const problemText = useTripProblemText(limits);
  if (!error) return { fieldErrors: {}, formError: null };
  const problem = error instanceof ApiError ? error.problem : undefined;
  if (problem?.code === "too_many_trips")
    return {
      fieldErrors: {},
      formError: t("too_many_trips", { max: limits?.maxTrips ?? 0 }),
    };
  if (!problem?.errors?.length)
    return {
      fieldErrors: {},
      formError: t(isUnanswered(error) ? "unanswered" : "generic"),
    };
  const problems = serverProblems(problem.errors);
  const fieldErrors: Partial<Record<TripField, string>> = {};
  for (const field of FIELDS_WITH_ERRORS)
    fieldErrors[field] = problemText(field, problems[field]) ?? undefined;
  // The interval and the stops are choices from the server's lists; they
  // have no error slot.
  return {
    fieldErrors,
    formError:
      problemText("interval", problems.interval) ??
      problemText("stops", problems.stops),
  };
}
