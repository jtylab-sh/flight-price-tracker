import type { GlobeMarker } from "../../ui/Globe";
import type { Airport } from "../airports/airports";
import type { PriceOption } from "../trips/trips";

/**
 * Each destination as a marker labelled with its price, ranked as listed
 * (cheapest first), so the cheaper label wins where two would overlap.
 */
export function destinationMarkers(
  options: readonly PriceOption[],
  byCode: ReadonlyMap<string, Airport>,
  price: (option: PriceOption) => string,
): GlobeMarker[] {
  return options.flatMap((option, rank) => {
    const point = byCode.get(option.destination);
    return point
      ? [{ id: option.destination, point, label: price(option), rank }]
      : [];
  });
}
