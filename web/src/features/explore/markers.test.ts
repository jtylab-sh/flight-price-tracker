import { describe, expect, it } from "vitest";
import type { Airport } from "../airports/airports";
import type { PriceOption } from "../trips/trips";
import { destinationMarkers } from "./markers";

const LIS = { code: "LIS", latitude: 38.77, longitude: -9.13 } as Airport;
const option = (destination: string, amount: number) =>
  ({ destination, price: { amount, currency: "EUR" } }) as PriceOption;

describe("destinations on the globe", () => {
  it("labels each known one with its price, the cheapest ranked first", () => {
    const markers = destinationMarkers(
      [option("XXX", 2900), option("LIS", 6500)],
      new Map([["LIS", LIS]]),
      ({ price }) => `€${String(price.amount / 100)}`,
    );
    expect(markers).toEqual([{ id: "LIS", point: LIS, label: "€65", rank: 1 }]);
  });
});
