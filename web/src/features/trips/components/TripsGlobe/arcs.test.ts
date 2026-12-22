import { describe, expect, it } from "vitest";
import type { Airport } from "../../../airports/airports";
import { tripArcs, tripMarkers } from "./arcs";

const airport = (code: string, latitude: number, longitude: number) =>
  ({ code, latitude, longitude }) as Airport;
const byCode = new Map(
  [
    airport("MXP", 45.63, 8.72),
    airport("BGY", 45.67, 9.7),
    airport("FNC", 32.69, -16.77),
  ].map((entry) => [entry.code, entry]),
);
const trips = [
  { id: 1, origins: ["MXP", "BGY"], destinations: ["FNC"] },
  { id: 2, origins: ["MXP"], destinations: ["XXX"] },
];

describe("trips on the globe", () => {
  it("draws every origin to every destination, skipping unknown codes", () => {
    expect(
      tripArcs(trips, byCode).map(({ id, from, to }) => [id, from, to]),
    ).toEqual([
      ["trip-1", byCode.get("MXP"), byCode.get("FNC")],
      ["trip-1", byCode.get("BGY"), byCode.get("FNC")],
    ]);
  });

  it("marks each known airport once", () => {
    expect(tripMarkers(trips, byCode).map(({ label }) => label)).toEqual([
      "MXP",
      "BGY",
      "FNC",
    ]);
  });
});
