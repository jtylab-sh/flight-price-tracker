// The map style as the globe draws it: OpenFreeMap's, with place names in
// the app's language and our arcs and markers on top. Applied by MapLibre's
// `transformStyle` to every style it loads, so a theme or language switch
// keeps the arcs and never blanks the globe.
import type {
  ExpressionSpecification,
  LayerSpecification,
  StyleSpecification,
} from "maplibre-gl";
import type { Language } from "../../app/i18n/language";
import {
  arcFeatures,
  markerFeatures,
  type GlobeArc,
  type GlobeMarker,
} from "./features";

export const ARCS = "fpt-arcs";
export const ARC_HITS = "fpt-arc-hits";
export const MARKERS = "fpt-markers";
export const MARKER_HITS = "fpt-marker-hits";

/** Design token colours, resolved for the current theme. */
export interface Colors {
  primary: string;
  surface: string;
  text: string;
}

export interface Overlay {
  arcs: readonly GlobeArc[];
  markers: readonly GlobeMarker[];
  language: Language;
  colors: Colors;
}

const HIGHLIGHTED: ExpressionSpecification = [
  "boolean",
  ["feature-state", "highlighted"],
  false,
];

/**
 * One line per place name, in the app's language, else in Latin letters
 * (the fonts have no glyphs for some scripts), else as the map has it.
 */
function localized(layer: LayerSpecification, language: Language) {
  if (layer.type !== "symbol") return layer;
  const field = JSON.stringify(layer.layout?.["text-field"] ?? "");
  if (!field.includes("name")) return layer;
  const name: ExpressionSpecification = [
    "coalesce",
    ["get", `name:${language}`],
    ["get", "name:latin"],
    ["get", "name"],
  ];
  return { ...layer, layout: { ...layer.layout, "text-field": name } };
}

export function withOverlay(
  style: StyleSpecification,
  { arcs, markers, language, colors }: Overlay,
): StyleSpecification {
  return {
    ...style,
    projection: { type: "globe" },
    sources: {
      ...style.sources,
      [ARCS]: { type: "geojson", data: arcFeatures(arcs), promoteId: "id" },
      [MARKERS]: {
        type: "geojson",
        data: markerFeatures(markers),
        promoteId: "id",
      },
    },
    layers: [
      ...style.layers.map((layer) => localized(layer, language)),
      ...overlayLayers(colors),
    ],
  };
}

function overlayLayers({
  primary,
  surface,
  text,
}: Colors): LayerSpecification[] {
  return [
    {
      id: ARCS,
      type: "line",
      source: ARCS,
      layout: { "line-cap": "round" },
      paint: {
        "line-color": primary,
        "line-width": ["case", HIGHLIGHTED, 4, 2],
        "line-opacity": ["case", HIGHLIGHTED, 1, 0.7],
      },
    },
    // Wide and invisible, so a thin arc or a small dot is easy to hit.
    {
      id: ARC_HITS,
      type: "line",
      source: ARCS,
      paint: { "line-width": 16, "line-opacity": 0 },
    },
    {
      id: MARKERS,
      type: "circle",
      source: MARKERS,
      paint: {
        "circle-radius": ["case", HIGHLIGHTED, 6, 4],
        "circle-color": primary,
        "circle-stroke-width": 1.5,
        "circle-stroke-color": surface,
      },
    },
    {
      id: MARKER_HITS,
      type: "circle",
      source: MARKERS,
      paint: { "circle-radius": 12, "circle-opacity": 0 },
    },
    {
      id: `${MARKERS}-labels`,
      type: "symbol",
      source: MARKERS,
      layout: {
        "text-field": ["get", "label"],
        // Labels that would collide are left out: the lowest rank is placed first.
        "symbol-sort-key": ["get", "rank"],
        // A font both OpenFreeMap styles use, so its glyphs exist.
        "text-font": ["Noto Sans Regular"],
        "text-size": 12,
        "text-anchor": "top",
        "text-offset": [0, 0.6],
      },
      paint: {
        "text-color": text,
        "text-halo-color": surface,
        "text-halo-width": 1.5,
      },
    },
  ];
}
