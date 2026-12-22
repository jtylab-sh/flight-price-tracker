import type { FeatureCollection } from "geojson";
import { greatCircle, type Point } from "./geo";

/** A great-circle line on the globe; arcs that share an id light up together. */
export interface GlobeArc {
  id: string;
  from: Point;
  to: Point;
}

/** A labelled point on the globe. */
export interface GlobeMarker {
  id: string;
  point: Point;
  label: string;
  /**
   * Where two labels would overlap, the lower rank shows (0 when not
   * given); the other marker stays, without its label until zoomed in.
   */
  rank?: number;
}

/**
 * One feature per arc id, with every line of that id in it: highlighting
 * and choosing work on features, so all of a trip's arcs act as one.
 */
export function arcFeatures(arcs: readonly GlobeArc[]): FeatureCollection {
  const lines = new Map<string, [number, number][][]>();
  for (const { id, from, to } of arcs) {
    lines.set(id, [...(lines.get(id) ?? []), greatCircle(from, to)]);
  }
  return {
    type: "FeatureCollection",
    features: [...lines].map(([id, coordinates]) => ({
      type: "Feature",
      properties: { id },
      geometry: { type: "MultiLineString", coordinates },
    })),
  };
}

export function markerFeatures(
  markers: readonly GlobeMarker[],
): FeatureCollection {
  return {
    type: "FeatureCollection",
    features: markers.map(({ id, point, label, rank = 0 }) => ({
      type: "Feature",
      properties: { id, label, rank },
      geometry: {
        type: "Point",
        coordinates: [point.longitude, point.latitude],
      },
    })),
  };
}

/** Every place the arcs and markers touch, for framing the camera. */
export function contentPoints(
  arcs: readonly GlobeArc[],
  markers: readonly GlobeMarker[],
): Point[] {
  return [
    ...arcs.flatMap(({ from, to }) => [from, to]),
    ...markers.map(({ point }) => point),
  ];
}
