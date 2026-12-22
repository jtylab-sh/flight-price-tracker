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
    airport("LIS", 38.77, -9.13),
    airport("OPO", 41.24, -8.68),
  ].map((entry) => [entry.code, entry]),
);
const none: string[] = [];
const trips = [
  {
    id: 1,
    origins: ["MXP", "BGY"],
    destinations: ["FNC"],
    returnOrigins: none,
    returnDestinations: none,
  },
  {
    id: 2,
    origins: ["MXP"],
    destinations: ["XXX"],
    returnOrigins: none,
    returnDestinations: none,
  },
];
const openJaw = {
  id: 3,
  origins: ["MXP", "BGY"],
  destinations: ["LIS"],
  returnOrigins: ["OPO"],
  returnDestinations: none,
};

describe("trips on the globe", () => {
  it("draws every origin to every destination, skipping unknown codes", () => {
    expect(
      tripArcs(trips, byCode).map(({ id, from, to }) => [id, from, to]),
    ).toEqual([
      ["trip-1", byCode.get("MXP"), byCode.get("FNC")],
      ["trip-1", byCode.get("BGY"), byCode.get("FNC")],
    ]);
  });

  it("draws an open jaw's way back under the same id, landing at the origins unless it names its own", () => {
    const arc = (from: string, to: string) => ({
      id: "trip-3",
      from: byCode.get(from),
      to: byCode.get(to),
    });
    expect(tripArcs([openJaw], byCode)).toEqual([
      arc("MXP", "LIS"),
      arc("BGY", "LIS"),
      arc("OPO", "MXP"),
      arc("OPO", "BGY"),
    ]);
    const toBergamo = { ...openJaw, returnDestinations: ["BGY"] };
    expect(tripArcs([toBergamo], byCode).slice(2)).toEqual([arc("OPO", "BGY")]);
  });

  it("marks each known airport once", () => {
    expect(
      tripMarkers([...trips, openJaw], byCode).map(({ label }) => label),
    ).toEqual(["MXP", "BGY", "FNC", "LIS", "OPO"]);
  });
});
