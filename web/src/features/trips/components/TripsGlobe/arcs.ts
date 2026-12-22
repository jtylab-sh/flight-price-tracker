import type { GlobeArc, GlobeMarker } from "../../../../ui/Globe";
import type { Airport } from "../../../airports/airports";
import type { Trip } from "../../trips";

type Route = Pick<
  Trip,
  "id" | "origins" | "destinations" | "returnOrigins" | "returnDestinations"
>;

/** A trip's arc id, "trip-12": the globe's ids are strings. */
export const tripId = (id: number) => `trip-${String(id)}`;

/** An open jaw's way back lands at its own airports, else at the origins. */
const landing = (trip: Route) =>
  trip.returnDestinations.length > 0 ? trip.returnDestinations : trip.origins;

/**
 * One arc for every origin and destination of each trip, under its id; an
 * open jaw also gets the arcs of its way back, under the same id, so both
 * ways light up and open the trip together. Other trips have no return
 * airports: one arc stands for both ways of a round trip.
 */
export function tripArcs(
  trips: readonly Route[],
  byCode: ReadonlyMap<string, Airport>,
): GlobeArc[] {
  const arcs = (id: number, starts: string[], ends: readonly string[]) =>
    starts.flatMap((start) =>
      ends.flatMap((end) => {
        const from = byCode.get(start);
        const to = byCode.get(end);
        return from && to ? [{ id: tripId(id), from, to }] : [];
      }),
    );
  return trips.flatMap((trip) => [
    ...arcs(trip.id, trip.origins, trip.destinations),
    ...arcs(trip.id, trip.returnOrigins, landing(trip)),
  ]);
}

/** Each airport of the trips once, named by its code. */
export function tripMarkers(
  trips: readonly Route[],
  byCode: ReadonlyMap<string, Airport>,
): GlobeMarker[] {
  const codes = new Set(
    trips.flatMap((trip) => [
      ...trip.origins,
      ...trip.destinations,
      ...trip.returnOrigins,
      ...trip.returnDestinations,
    ]),
  );
  return [...codes].flatMap((code) => {
    const point = byCode.get(code);
    return point ? [{ id: code, point, label: code }] : [];
  });
}
