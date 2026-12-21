import { describe, expect, it } from "vitest";
import { loadAirportData } from "./airports";
import { distanceKm, nearestAirports } from "./nearest";

const data = await loadAirportData();

const offered = (latitude: number, longitude: number) =>
  nearestAirports(data.airports, { latitude, longitude });
const ticked = (latitude: number, longitude: number) =>
  offered(latitude, longitude)
    .filter((entry) => entry.preselected)
    .map((entry) => entry.airport.code);

describe("distanceKm", () => {
  const origin = { latitude: 0, longitude: 0 };

  it("measures the great circle", () => {
    expect(distanceKm(origin, { latitude: 90, longitude: 0 })).toBeCloseTo(
      10007.6,
      0,
    );
    expect(distanceKm(origin, { latitude: 0, longitude: 180 })).toBeCloseTo(
      20015.1,
      0,
    );
  });
});

describe("nearestAirports", () => {
  it("offers Milan's airports nearest first, ticking the three big ones", () => {
    const milan = offered(45.4642, 9.19);
    expect(milan.map(({ airport }) => airport.code)).toEqual([
      "LIN",
      "MXP",
      "BGY",
      "LUG",
      "VBS",
    ]);
    expect(milan.every(({ distanceKm }) => distanceKm <= 100)).toBe(true);
    expect(ticked(45.4642, 9.19)).toEqual(["LIN", "MXP", "BGY"]);
  });

  it("always ticks the nearest airport", () => {
    expect(ticked(46.0037, 8.9511)).toContain("LUG");
  });

  it("does not tick a large airport further than 50 km", () => {
    expect(ticked(33.06, -16.34)).toEqual(["PXO"]);
    expect(offered(33.06, -16.34).map(({ airport }) => airport.code)).toContain(
      "FNC",
    );
    expect(ticked(45.4408, 12.3155)).not.toContain("TRS");
  });

  it("offers nothing in the middle of the ocean", () => {
    expect(offered(0, -30)).toEqual([]);
  });
});
