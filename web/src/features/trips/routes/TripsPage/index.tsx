import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { useTranslations } from "use-intl";
import { loadTripPage } from "../../../../app/routeModules";
import { logger } from "../../../../lib/logger";
import { ButtonLink } from "../../../../ui/ButtonLink";
import { EmptyTrips } from "../../components/EmptyTrips";
import { LoadError } from "../../../../ui/LoadError";
import { NoSourceNotice } from "../../components/NoSourceNotice";
import { TripCard } from "../../components/TripCard";
import { TripListSkeleton } from "../../components/TripListSkeleton";
import { TripsGlobe } from "../../components/TripsGlobe";
import { serverInfoQuery, tripQuery, tripsQuery } from "../../queries";
import { tripStatus, type Trip } from "../../trips";
import { useNow } from "../../../../lib/now";
import styles from "./index.module.css";

export function TripsPage() {
  const t = useTranslations("trips");
  const trips = useQuery(tripsQuery);
  const server = useQuery(serverInfoQuery);
  const [highlighted, setHighlighted] = useState<number | null>(null);
  return (
    <section className={styles.page} aria-labelledby="trips-title">
      <header className={styles.header}>
        <h1 id="trips-title">{t("title")}</h1>
        {trips.data && trips.data.length > 0 && (
          <ButtonLink to="/trips/new">{t("add")}</ButtonLink>
        )}
      </header>
      <div className={styles.globe}>
        <TripsGlobe trips={trips.data} highlighted={highlighted} />
      </div>
      <div className={styles.content}>
        {server.data?.priceSource === false && <NoSourceNotice />}
        {trips.isPending ? (
          <TripListSkeleton />
        ) : trips.isError ? (
          <LoadError
            message={t("loadFailed")}
            retryLabel={t("retry")}
            onRetry={() => void trips.refetch()}
          />
        ) : trips.data.length === 0 ? (
          <EmptyTrips />
        ) : (
          <TripList trips={trips.data} onHighlight={setHighlighted} />
        )}
      </div>
    </section>
  );
}

interface TripListProps {
  trips: Trip[];
  /** The trip pointed at or focused, null when none is. */
  onHighlight: (id: number | null) => void;
}

function TripList({ trips, onHighlight }: TripListProps) {
  const queryClient = useQueryClient();
  const now = useNow();
  // Hovering or focusing a card loads its page and its data before the click,
  // and lights up its arcs on the globe.
  const preload = (id: number) => () => {
    onHighlight(id);
    queryClient.query(tripQuery(id)).catch(() => undefined);
    loadTripPage().catch((error: unknown) => {
      logger.warn("route preload failed", { error });
    });
  };
  return (
    <ul className={styles.list}>
      {trips.map((trip) => (
        <li key={trip.id}>
          <TripCard
            trip={trip}
            status={tripStatus(trip, now)}
            now={now}
            onIntent={preload(trip.id)}
            onLeave={() => {
              onHighlight(null);
            }}
          />
        </li>
      ))}
    </ul>
  );
}
