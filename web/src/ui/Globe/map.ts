// The MapLibre side of the globe, in a chunk of its own that loads once the
// browser is idle after the first paint. Nothing here knows about React.
import {
  Map as MapLibreMap,
  setWorkerUrl,
  type GeoJSONSource,
  type MapLayerMouseEvent,
  type SpriteSpecification,
} from "maplibre-gl";
import "maplibre-gl/dist/maplibre-gl.css";
import workerUrl from "maplibre-gl/dist/maplibre-gl-worker.mjs?url";
import type { Language } from "../../app/i18n/language";
import type { Theme } from "../../app/theme/theme";
import { logger } from "../../lib/logger";
import {
  arcFeatures,
  contentPoints,
  markerFeatures,
  type GlobeArc,
  type GlobeMarker,
} from "./features";
import { centerOf, wholeGlobeZoom } from "./geo";
import {
  ARC_HITS,
  ARCS,
  MARKER_HITS,
  MARKERS,
  withOverlay,
  type Colors,
} from "./style";

// MapLibre looks for its worker next to its own file, which the build
// renames; the build copies the worker as a hashed asset instead.
setWorkerUrl(workerUrl);

// OpenFreeMap: OpenStreetMap vector tiles, free, no key.
const STYLES: Record<Theme, string> = {
  light: "https://tiles.openfreemap.org/styles/positron",
  dark: "https://tiles.openfreemap.org/styles/dark",
};

/** Every new tile asks for the icons: a host that is down gets a pause. */
const ICONS_RETRY_MS = 5000;

export interface GlobeView {
  /** Names the canvas for screen readers. */
  label: string;
  theme: Theme;
  language: Language;
  arcs: readonly GlobeArc[];
  markers: readonly GlobeMarker[];
  /** The arcs and markers with this id stand out. */
  highlighted: string | null;
  /** Whether arcs and markers can be chosen (a pointer cursor over them). */
  selectable: { arcs: boolean; markers: boolean };
}

export interface GlobeOptions {
  /** MapLibre's own texts, by its keys. */
  locale: Record<string, string>;
  reducedMotion: boolean;
  /** The globe has drawn. */
  onReady: () => void;
  /** Its style could not be loaded; the map is gone. */
  onFail: (error: unknown) => void;
  onSelectArc: (id: string) => void;
  onSelectMarker: (id: string) => void;
  /** The pointer is on a marker (its id), or left the last one (null). */
  onHoverMarker: (id: string | null) => void;
}

export interface Globe {
  update: (view: GlobeView) => void;
  remove: () => void;
}

/** Throws when the browser has no WebGL 2. */
export function createGlobe(
  container: HTMLElement,
  initial: GlobeView,
  options: GlobeOptions,
): Globe {
  let view = initial;
  let styleLoaded = false;
  let removed = false;
  // The camera frames the content each time it changes, and on a resize,
  // until someone moves the globe: then it never moves by itself again.
  let touched = false;
  let framed = contentKey(view);
  let hovered: string | null = null;
  let iconSheet: SpriteSpecification = [];
  let icons: Promise<void> | undefined;

  // Centred on the content, else on the browser's time zone; the whole
  // globe in view.
  const camera = () => {
    const center = centerOf(contentPoints(view.arcs, view.markers));
    const latitude = center?.latitude ?? 30;
    const longitude = center?.longitude ?? -new Date().getTimezoneOffset() / 4;
    const { clientWidth, clientHeight } = container;
    return {
      center: [longitude, latitude] as [number, number],
      zoom: wholeGlobeZoom(clientWidth, clientHeight, latitude),
    };
  };

  const map = new MapLibreMap({
    container,
    style: STYLES[view.theme],
    // Every style it loads, the first and each switch, gets our layers, and
    // goes without its icon sheet until a tile has needed it (below).
    transformStyle: (previous, next) => {
      const { sprite, ...style } = withOverlay(next, {
        ...view,
        colors: tokenColors(container),
      });
      iconSheet = sprite ?? [];
      return previous?.sprite ? { ...style, sprite: iconSheet } : style;
    },
    ...camera(),
    attributionControl: false,
    cooperativeGestures: true,
    fadeDuration: options.reducedMotion ? 0 : 300,
    locale: options.locale,
  });
  map.getCanvas().setAttribute("aria-label", view.label);
  // No icon shows at the zoom the globe opens at, so the sheet comes with the
  // first tile that has one, and that tile waits for it. When the download
  // fails, the tile is drawn without its icons; a tile that needs one later
  // tries again, and its sheet brings the missing icons too.
  // `map.setSprite` does not tell when the sheet is there; the style's does.
  map.setMissingStyleImageResolver(() => {
    icons ??= new Promise((resolve) => {
      map.style.setSprite(iconSheet, {}, (error: Error | undefined) => {
        if (error)
          setTimeout(() => {
            icons = undefined;
          }, ICONS_RETRY_MS);
        resolve();
      });
    });
    return icons;
  });

  const remove = () => {
    if (removed) return;
    removed = true;
    map.remove();
  };
  const source = (id: string) => map.getSource<GeoJSONSource>(id);
  const light = (id: string | null, on: boolean) => {
    if (id === null) return;
    for (const name of [ARCS, MARKERS])
      if (source(name))
        map.setFeatureState({ source: name, id }, { highlighted: on });
  };

  map.on("style.load", () => {
    styleLoaded = true;
  });
  map.once("load", options.onReady);
  // Only a style that cannot load is fatal; a missing tile or glyph is not,
  // and a later style that fails leaves the current one in place (a dark
  // app over a light map), which is worth a line in the log.
  map.on("error", ({ error }) => {
    if (styleLoaded) {
      if (isStyleRequest(error))
        logger.warn("map style switch failed", { theme: view.theme, error });
      return;
    }
    remove();
    options.onFail(error);
  });
  // A new style starts without feature states.
  map.on("styledata", () => {
    light(view.highlighted, true);
  });
  map.on("movestart", (event) => {
    if ("originalEvent" in event && event.originalEvent) touched = true;
  });
  map.on("resize", () => {
    if (!touched) map.jumpTo(camera());
  });

  const onChoose = (
    layer: string,
    choose: (id: string, event: MapLayerMouseEvent) => void,
    allowed: () => boolean,
  ) => {
    map.on("click", layer, (event) => {
      const id: unknown = event.features?.[0]?.properties.id;
      if (allowed() && typeof id === "string") choose(id, event);
    });
    map.on("mouseenter", layer, () => {
      if (allowed()) map.getCanvas().style.cursor = "pointer";
    });
    map.on("mouseleave", layer, () => {
      map.getCanvas().style.cursor = "";
    });
  };
  onChoose(MARKER_HITS, options.onSelectMarker, () => view.selectable.markers);
  const hover = (id: string | null) => {
    if (id === hovered) return;
    hovered = id;
    options.onHoverMarker(id);
  };
  map.on("mousemove", MARKER_HITS, ({ features }) => {
    const id: unknown = features?.[0]?.properties.id;
    hover(typeof id === "string" ? id : null);
  });
  map.on("mouseleave", MARKER_HITS, () => {
    hover(null);
  });
  // A marker at the end of an arc wins over the arc.
  onChoose(
    ARC_HITS,
    (id, { point }) => {
      const onMarker =
        view.selectable.markers &&
        map.queryRenderedFeatures(point, { layers: [MARKER_HITS] }).length > 0;
      if (!onMarker) options.onSelectArc(id);
    },
    () => view.selectable.arcs,
  );

  return {
    update(next) {
      if (removed) return;
      const previous = view;
      view = next;
      map.getCanvas().setAttribute("aria-label", next.label);
      if (previous.arcs !== next.arcs)
        void source(ARCS)?.setData(arcFeatures(next.arcs));
      if (previous.markers !== next.markers)
        void source(MARKERS)?.setData(markerFeatures(next.markers));
      const content = contentKey(next);
      if (!touched && content !== framed) {
        framed = content;
        map.jumpTo(camera());
      }
      // The same transform runs on the new style: our layers stay.
      if (previous.theme !== next.theme || previous.language !== next.language)
        map.setStyle(STYLES[next.theme]);
      if (previous.highlighted !== next.highlighted) {
        light(previous.highlighted, false);
        light(next.highlighted, true);
      }
    },
    remove,
  };
}

/** What the camera frames: every place of the content, in order. */
const contentKey = ({ arcs, markers }: GlobeView) =>
  JSON.stringify(contentPoints(arcs, markers));

/** Whether a failure is the download of one of our styles. */
const isStyleRequest = (error: object) =>
  "url" in error && Object.values(STYLES).some((url) => url === error.url);

/** The design tokens' colours in the current theme, as MapLibre takes them. */
function tokenColors(container: HTMLElement): Colors {
  const color = (token: string) => {
    const probe = document.createElement("span");
    probe.style.color = `var(${token})`;
    container.append(probe);
    const resolved = getComputedStyle(probe).color;
    probe.remove();
    return resolved;
  };
  return {
    primary: color("--md-sys-color-primary"),
    surface: color("--md-sys-color-surface"),
    text: color("--md-sys-color-on-surface"),
  };
}
