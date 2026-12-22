import { describe, expect, it } from "vitest";
import { arcFeatures } from "./features";

const MILAN = { latitude: 45.63, longitude: 8.72 };
const BERGAMO = { latitude: 45.67, longitude: 9.7 };
const FUNCHAL = { latitude: 32.69, longitude: -16.77 };

describe("arcFeatures", () => {
  it("makes one feature per id, holding every line of it", () => {
    const { features } = arcFeatures([
      { id: "1", from: MILAN, to: FUNCHAL },
      { id: "2", from: MILAN, to: BERGAMO },
      { id: "1", from: BERGAMO, to: FUNCHAL },
    ]);
    expect(
      features.map(({ properties, geometry }) => [
        (properties as { id: string } | null)?.id,
        geometry.type === "MultiLineString" && geometry.coordinates.length,
      ]),
    ).toEqual([
      ["1", 2],
      ["2", 1],
    ]);
  });
});
