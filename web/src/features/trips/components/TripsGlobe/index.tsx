import { useQuery } from "@tanstack/react-query";
import { useNavigate } from "react-router";
import { useTranslations } from "use-intl";
import { useIdle } from "../../../../lib/idle";
import { Globe } from "../../../../ui/Globe";
import { airportsQuery } from "../../../airports/useAirports";
import type { Trip } from "../../trips";
import { tripArcs, tripId, tripMarkers } from "./arcs";

interface Props {
  /** Undefined while the list loads. */
  trips: readonly Trip[] | undefined;
  /** The trip whose arcs stand out. */
  highlighted: number | null;
}

/** Every trip as arcs on the globe; choosing one opens it. */
export function TripsGlobe({ trips, highlighted }: Props) {
  const t = useTranslations("trips");
  const navigate = useNavigate();
  // The airport list places the arcs: it loads with the globe, once the
  // browser is idle, and only when there are trips.
  const idle = useIdle();
  const list = trips ?? [];
  const airports = useQuery({
    ...airportsQuery,
    enabled: idle && list.length > 0,
  });
  const byCode = airports.data?.byCode ?? new Map();
  return (
    <Globe
      label={t("globe", { count: list.length })}
      arcs={tripArcs(list, byCode)}
      markers={tripMarkers(list, byCode)}
      highlighted={highlighted === null ? null : tripId(highlighted)}
      onArcSelect={(id) => void navigate(`/trips/${id.replace(/^trip-/, "")}`)}
      pending={trips === undefined || (list.length > 0 && airports.isPending)}
    />
  );
}
