import type { Airport } from "./airports";

export interface Position {
  latitude: number;
  longitude: number;
}

export interface NearbyAirport {
  airport: Airport;
  distanceKm: number;
  /** Offered ticked: the nearest airport, and large ones close by. */
  preselected: boolean;
}

/** How far "Use my location" looks, and how many airports it offers. */
export const NEARBY_RADIUS_KM = 100;
const NEARBY_LIMIT = 5;
/**
 * Large airports this close are ticked too: Malpensa (40 km) and Bergamo
 * (46 km) from Milan, not Funchal from Porto Santo (56 km, across the sea).
 */
const LARGE_TICK_KM = 50;
const MEAN_EARTH_RADIUS_KM = 6371.0088;

const radians = (degrees: number) => (degrees * Math.PI) / 180;

/** Great-circle distance (haversine). */
export function distanceKm(from: Position, to: Position): number {
  const dLat = radians(to.latitude - from.latitude);
  const dLon = radians(to.longitude - from.longitude);
  const h =
    Math.sin(dLat / 2) ** 2 +
    Math.cos(radians(from.latitude)) *
      Math.cos(radians(to.latitude)) *
      Math.sin(dLon / 2) ** 2;
  return 2 * MEAN_EARTH_RADIUS_KM * Math.asin(Math.min(1, Math.sqrt(h)));
}

/**
 * The closest airports within reach, nearest first. The nearest is always
 * ticked, and so are large airports within 50 km; the rest are offered
 * unticked. From Milan: Linate, Malpensa and Bergamo ticked, Lugano and
 * Brescia offered. From Porto Santo: its own airport, not Funchal.
 */
export function nearestAirports(
  airports: readonly Airport[],
  position: Position,
): NearbyAirport[] {
  return airports
    .map((airport) => ({ airport, distanceKm: distanceKm(position, airport) }))
    .filter(({ distanceKm }) => distanceKm <= NEARBY_RADIUS_KM)
    .sort((a, b) => a.distanceKm - b.distanceKm)
    .slice(0, NEARBY_LIMIT)
    .map((entry, index) => ({
      ...entry,
      preselected:
        index === 0 ||
        (entry.airport.size === "large" && entry.distanceKm <= LARGE_TICK_KM),
    }));
}
