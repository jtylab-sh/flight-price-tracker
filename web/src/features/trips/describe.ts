import { mutationOptions, useMutation } from "@tanstack/react-query";
import { api, unwrap, type Schemas } from "../../api";
import { emptyTripForm, type TripFormValues } from "./form";

type TripDraft = Schemas["TripDraft"];

/** Reads a text about a trip: each call is one to a model, and costs. */
export const describeTripMutation = mutationOptions({
  mutationFn: (text: string) =>
    unwrap(api.POST("/api/describe-trip", { body: { text } })),
  // What was typed is forgotten a second after the page is left.
  gcTime: 1_000,
});

export const useDescribeTrip = () => useMutation(describeTripMutation);

/** Whether a text said anything about a trip. */
export const saysTrip = (draft: TripDraft) =>
  Object.values(draft)
    .flat()
    .some((value) => value !== null);

/** What the form starts with: the draft under the form's names. */
export const fromDraft = (
  draft: TripDraft,
  stopChoices: readonly number[],
): Partial<TripFormValues> => ({
  tripType: draft.tripType ?? emptyTripForm.tripType,
  origins: draft.origins,
  destinations: draft.destinations,
  returnOrigins: draft.returnOrigins,
  returnDestinations: draft.returnDestinations,
  windowStart: draft.earliestDeparture,
  windowEnd: draft.latestReturn,
  minDays: draft.minStayDays,
  maxDays: draft.maxStayDays,
  // More than the form offers is any number: the field could not show it.
  maxStops: stopChoices.find((stops) => stops === draft.maxStops) ?? null,
  maxTravelMinutes: draft.maxTravelMinutes,
  departureWeekdays: draft.departureWeekdays,
  returnWeekdays: draft.returnWeekdays,
  passengers: draft.passengers ?? emptyTripForm.passengers,
});
