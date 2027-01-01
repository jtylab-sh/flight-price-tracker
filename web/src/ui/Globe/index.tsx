import { useEffect, useEffectEvent, useRef, useState } from "react";
import { useTranslations } from "use-intl";
import { useLanguage } from "../../app/i18n/useLanguage";
import { useTheme } from "../../app/theme/useTheme";
import { useIdle } from "../../lib/idle";
import { logger } from "../../lib/logger";
import { NewTab } from "../ExternalLink";
import type { GlobeArc, GlobeMarker } from "./features";
import type { Globe as Controller, GlobeView } from "./map";
import styles from "./index.module.css";

export type { GlobeArc, GlobeMarker };

interface Props {
  /** What the globe shows, for screen readers. */
  label: string;
  arcs: readonly GlobeArc[];
  markers: readonly GlobeMarker[];
  /** The arcs and markers with this id stand out. */
  highlighted?: string | null;
  /** Makes arcs choosable. */
  onArcSelect?: (id: string) => void;
  /** Makes markers choosable. */
  onMarkerSelect?: (id: string) => void;
  /** The pointer is on a marker (its id), or left it (null). */
  onMarkerHover?: (id: string | null) => void;
  /** The content is still coming: the placeholder stays, so nothing jumps. */
  pending?: boolean;
}

type MapState = "loading" | "drawn" | "failed";

const CREDITS = [
  ["OpenFreeMap", "https://openfreemap.org"],
  ["© OpenMapTiles", "https://www.openmaptiles.org/"],
  ["© OpenStreetMap", "https://www.openstreetmap.org/copyright"],
] as const;

/**
 * The MapLibre globe. Its code loads once the browser is idle after the
 * first paint, behind a CSS globe that stays when the browser has no WebGL
 * or the map's style cannot be loaded.
 */
export function Globe({
  label,
  arcs,
  markers,
  highlighted = null,
  onArcSelect,
  onMarkerSelect,
  onMarkerHover,
  pending = false,
}: Props) {
  const t = useTranslations("globe");
  const { theme } = useTheme();
  const { language } = useLanguage();
  const idle = useIdle();
  const container = useRef<HTMLDivElement>(null);
  const [globe, setGlobe] = useState<Controller | null>(null);
  const [mapState, setMapState] = useState<MapState>("loading");
  const view: GlobeView = {
    label,
    theme,
    language,
    arcs,
    markers,
    highlighted,
    selectable: {
      arcs: onArcSelect !== undefined,
      markers: onMarkerSelect !== undefined,
    },
  };
  const currentView = useEffectEvent(() => view);
  const selectArc = useEffectEvent((id: string) => onArcSelect?.(id));
  const selectMarker = useEffectEvent((id: string) => onMarkerSelect?.(id));
  const hoverMarker = useEffectEvent((id: string | null) =>
    onMarkerHover?.(id),
  );
  const fail = useEffectEvent((error: unknown) => {
    logger.warn("globe unavailable", { error });
    setMapState("failed");
  });
  const locale = useEffectEvent(() => ({
    "CooperativeGesturesHandler.WindowsHelpText": t("ctrlScroll"),
    "CooperativeGesturesHandler.MacHelpText": t("cmdScroll"),
    "CooperativeGesturesHandler.MobileHelpText": t("twoFingers"),
  }));

  useEffect(() => {
    if (!idle) return;
    let cancelled = false;
    let created: Controller | undefined;
    import("./map")
      .then(({ createGlobe }) => {
        if (cancelled || !container.current) return;
        created = createGlobe(container.current, currentView(), {
          locale: locale(),
          reducedMotion: matchMedia("(prefers-reduced-motion: reduce)").matches,
          onReady: () => {
            setMapState("drawn");
          },
          onFail: fail,
          onSelectArc: selectArc,
          onSelectMarker: selectMarker,
          onHoverMarker: hoverMarker,
        });
        setGlobe(created);
      })
      .catch(fail);
    return () => {
      cancelled = true;
      created?.remove();
    };
  }, [idle]);

  const { arcs: arcsSelectable, markers: markersSelectable } = view.selectable;
  useEffect(() => {
    globe?.update(currentView());
  }, [
    globe,
    label,
    theme,
    language,
    arcs,
    markers,
    highlighted,
    arcsSelectable,
    markersSelectable,
  ]);

  const status =
    mapState === "drawn" ? (pending ? "loading" : "ready") : mapState;
  return (
    <div className={styles.globe} data-globe={status}>
      <div className={styles.area}>
        <div ref={container} className={styles.map} />
      </div>
      <p className={styles.credit}>
        {CREDITS.map(([name, href]) => (
          <a key={href} href={href} target="_blank" rel="noreferrer">
            {name}
            <NewTab />
          </a>
        ))}
      </p>
    </div>
  );
}
