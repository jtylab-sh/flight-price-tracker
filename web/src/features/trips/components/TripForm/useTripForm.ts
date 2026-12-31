import { useEffect, useRef, useState } from "react";
import { flushSync } from "react-dom";
import { utcDay } from "../../../../lib/dates";
import {
  checkTripForm,
  sameField,
  sameValue,
  type TripField,
  type TripFormValues,
  type TripLimits,
} from "../../form";
import { useNow } from "../../../../lib/now";
import { forType } from "../../tripTypes";
import { useTripProblemText } from "../../useTripProblemText";

/**
 * The trip form's values and what to say about each field. Problems show
 * after the first submit, or from the start with `isFilled`; the server's messages stay until their field
 * changes. With `isEdit`, `initial` is the saved trip, which may keep its
 * old dates while only its name changes; a new trip's starting values,
 * filled in by Explore, are checked like typed ones. A trip read again
 * while the form is open does not move its `start`: what is on screen, and
 * so what counts as changed, comes from there.
 */
export function useTripForm(
  initial: TripFormValues,
  limits: TripLimits,
  serverErrors: Partial<Record<TripField, string>>,
  onSubmit: (values: TripFormValues, start: TripFormValues) => void,
  isEdit: boolean,
  isFilled: boolean,
) {
  const problemText = useTripProblemText(limits);
  const today = utcDay(useNow());
  const form = useRef<HTMLFormElement | null>(null);
  // Everything typed is kept, so switching the type back brings it back;
  // the form shows, checks and sends only what the type takes.
  const [start] = useState(initial);
  const [typed, setTyped] = useState(start);
  const values = forType(typed);
  const [submitted, setSubmitted] = useState(isFilled ? start : null);
  const problems = checkTripForm(
    values,
    today,
    limits,
    isEdit ? start : undefined,
  );

  const errorOf = (field: TripField): string | null => {
    const fromServer = serverErrors[field];
    if (submitted && fromServer && sameField(field, values, submitted))
      return fromServer;
    return submitted ? problemText(field, problems[field]) : null;
  };

  // A refusal from the server focuses its first field, as the form's own
  // problems do: once per refusal (a new Save clears the last one), not
  // again when only its words change.
  const refused = Object.keys(serverErrors).length > 0;
  const [isUntold, setIsUntold] = useState(false);
  useEffect(() => {
    if (refused) setIsUntold(!focusFirstInvalid(form.current));
  }, [refused]);

  return {
    start,
    values,
    // No field on screen could say what was refused.
    isUntold: refused && isUntold,
    // A refused trip is read again: known once its new values are here.
    isOutdated: isEdit && refused && !sameValue(start, initial),
    today,
    errorOf,
    submitted,
    change: (change: Partial<TripFormValues>) => {
      setTyped((current) => ({ ...current, ...change }));
    },
    /** Sends the values if they pass, else focuses the first invalid field. */
    submit: (element: HTMLFormElement) => {
      form.current = element;
      // Render the errors now, so the first invalid field can take the focus.
      flushSync(() => {
        // A new object at every Save, also of the same values.
        setSubmitted({ ...values });
      });
      if (Object.keys(problems).length > 0 || element.querySelector(UNPICKED)) {
        focusFirstInvalid(element);
        return;
      }
      onSubmit(values, start);
    },
  };
}

export type TripFormState = ReturnType<typeof useTripForm>;

/** A search box that still holds text: an airport typed but not picked. */
const UNPICKED = '[role="combobox"]:not(:placeholder-shown)';

/**
 * Focuses the first invalid field, opening the closed section it is in; a
 * radio group by its chosen button. False when there is none.
 */
function focusFirstInvalid(form: HTMLFormElement | null): boolean {
  const invalid = form?.querySelector<HTMLElement>('[aria-invalid="true"]');
  const field = invalid?.matches('[role="radiogroup"]')
    ? invalid.querySelector<HTMLElement>("input:checked")
    : invalid;
  const section = field?.closest("details");
  if (section) section.open = true;
  field?.focus();
  return field != null;
}
