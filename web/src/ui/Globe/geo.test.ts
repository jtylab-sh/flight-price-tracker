import { describe, expect, it } from "vitest";
import { centerOf, greatCircle } from "./geo";

const MILAN = { latitude: 45.63, longitude: 8.72 };
const FUNCHAL = { latitude: 32.69, longitude: -16.77 };
const TOKYO = { latitude: 35.55, longitude: 139.78 };
const LOS_ANGELES = { latitude: 33.94, longitude: -118.41 };

describe("greatCircle", () => {
  it("starts and ends at the two places", () => {
    const line = greatCircle(MILAN, FUNCHAL);
    expect(line).toHaveLength(65);
    expect(line[0]?.[0]).toBeCloseTo(8.72);
    expect(line[0]?.[1]).toBeCloseTo(45.63);
    expect(line.at(-1)?.[0]).toBeCloseTo(-16.77);
    expect(line.at(-1)?.[1]).toBeCloseTo(32.69);
  });

  it("follows the equator along it and bends north over the Pacific", () => {
    const [, latitude] = greatCircle(
      { latitude: 0, longitude: 0 },
      { latitude: 0, longitude: 90 },
    )[32] ?? [0, 0];
    expect(latitude).toBeCloseTo(0);
    const middle = greatCircle(TOKYO, LOS_ANGELES)[32];
    expect(middle?.[1]).toBeGreaterThan(45);
  });

  it("crosses the date line without a jump", () => {
    const line = greatCircle(TOKYO, LOS_ANGELES);
    for (let i = 1; i < line.length; i++) {
      expect(
        Math.abs((line[i]?.[0] ?? 0) - (line[i - 1]?.[0] ?? 0)),
      ).toBeLessThan(5);
    }
    expect(line.at(-1)?.[0]).toBeCloseTo(-118.41 + 360);
  });

  it("draws a straight piece for the same place, without NaN", () => {
    expect(greatCircle(MILAN, MILAN)).toEqual([
      [8.72, 45.63],
      [8.72, 45.63],
    ]);
  });
});

describe("centerOf", () => {
  it("is the middle of the places, or null without any", () => {
    const center = centerOf([
      { latitude: 0, longitude: 170 },
      { latitude: 0, longitude: -170 },
    ]);
    expect(center?.latitude).toBeCloseTo(0);
    expect(Math.abs(center?.longitude ?? 0)).toBeCloseTo(180);
    expect(centerOf([])).toBeNull();
  });
});
