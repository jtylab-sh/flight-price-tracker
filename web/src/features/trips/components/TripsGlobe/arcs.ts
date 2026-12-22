import type { GlobeArc, GlobeMarker } from "../../../../ui/Globe";
import type { Airport } from "../../../airports/airports";
import type { Trip } from "../../trips";

type Route = Pick<Trip, "id" | "origins" | "destinations">;

/** A trip's arc id, "trip-12": the globe's ids are strings. */
export const tripId = (id: number) => `trip-${String(id)}`;

/** One arc for every origin and destination of each trip, under its id. */
export function tripArcs(
  trips: readonly Route[],
  byCode: ReadonlyMap<string, Airport>,
): GlobeArc[] {
  return trips.flatMap(({ id, origins, destinations }) =>
    origins.flatMap((origin) =>
      destinations.flatMap((destination) => {
        const from = byCode.get(origin);
        const to = byCode.get(destination);
        return from && to ? [{ id: tripId(id), from, to }] : [];
      }),
    ),
  );
}

/** Each airport of the trips once, named by its code. */
export function tripMarkers(
  trips: readonly Route[],
  byCode: ReadonlyMap<string, Airport>,
): GlobeMarker[] {
  const codes = new Set(
    trips.flatMap(({ origins, destinations }) => [...origins, ...destinations]),
  );
  return [...codes].flatMap((code) => {
    const point = byCode.get(code);
    return point ? [{ id: code, point, label: code }] : [];
  });
}
