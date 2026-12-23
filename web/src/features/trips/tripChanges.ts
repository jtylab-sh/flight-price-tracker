import type { Schemas } from "../../api";
import { sameValue, type TripFormValues } from "./form";
import { toNewTrip } from "./trips";
import { backTo } from "./tripTypes";

const AIRPORTS = [
  "origins",
  "destinations",
  "returnOrigins",
  "returnDestinations",
] as const;

const without = (codes: string[], others: string[]) =>
  codes.filter((code) => !others.includes(code));

/**
 * What an edit changed since the form's start, and nothing else: the rest
 * may have changed elsewhere meanwhile.
 */
export function tripChanges(
  start: TripFormValues,
  values: TripFormValues,
): Schemas["TripChanges"] {
  const before = toNewTrip(start);
  const after = toNewTrip(values);
  const changes: Schemas["TripChanges"] = Object.fromEntries(
    Object.entries(after).filter(
      ([key, value]) => !sameValue(before[key as keyof typeof before], value),
    ),
  );
  // One value on screen: never a day chosen here with one from elsewhere.
  const { earliestDeparture, latestReturn } = after;
  if (changes.earliestDeparture ?? changes.latestReturn)
    Object.assign(changes, { earliestDeparture, latestReturn });
  // Without its own the way back shows the origins, and the server has them.
  if (start.tripType === "open_jaw") before.returnDestinations = backTo(start);
  for (const key of AIRPORTS)
    // An empty list goes whole: it means none, or back to the origins.
    if (changes[key] && before[key].length > 0 && after[key].length > 0)
      changes[key] = {
        add: without(after[key], before[key]),
        remove: without(before[key], after[key]),
      };
  return changes;
}
