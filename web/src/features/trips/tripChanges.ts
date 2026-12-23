import type { Schemas } from "../../api";
import { sameValue, type TripFormValues } from "./form";
import { toNewTrip } from "./trips";

/** Lists where an empty one means none: changed airport by airport. */
const AIRPORTS = ["origins", "destinations", "returnOrigins"] as const;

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
  for (const key of AIRPORTS)
    if (changes[key])
      changes[key] = {
        add: after[key].filter((code) => !before[key].includes(code)),
        remove: before[key].filter((code) => !after[key].includes(code)),
      };
  return changes;
}
