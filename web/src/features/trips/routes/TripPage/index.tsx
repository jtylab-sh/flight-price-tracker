import { useQuery } from "@tanstack/react-query";
import { useParams } from "react-router";
import { useTranslations } from "use-intl";
import { isNotFound } from "../../../../api";
import { BestPrice } from "../../components/BestPrice";
import { CheckFailure } from "../../components/CheckFailure";
import { LoadError } from "../../../../ui/LoadError";
import { PageTitle } from "../../../../ui/PageTitle";
import { OptionRow } from "../../components/OptionRow";
import { PriceChart } from "../../components/PriceChart";
import { TripChecks } from "../../components/TripChecks";
import { TripHeader } from "../../components/TripHeader";
import { TripNotFound } from "../../components/TripNotFound";
import { TripPageSkeleton } from "../../components/TripPageSkeleton";
import { tripId } from "../../loaders";
import { serverInfoQuery, useTrip } from "../../queries";
import { tripStatus, type PriceOption, type TripDetail } from "../../trips";
import { useNow } from "../../../../lib/now";
import { SourceReport } from "../../../sources/components/SourceReport";
import { tripFound } from "../../../sources/sources";
import { Skeleton } from "../../../../ui/Skeleton";
import styles from "./index.module.css";

export function TripPage() {
  const id = tripId(useParams().id);
  return id === null ? <TripNotFound /> : <TripLoader key={id} id={id} />;
}

function TripLoader({ id }: { id: number }) {
  const t = useTranslations("trip");
  const trip = useTrip(id);
  // Before the data: a trip deleted elsewhere keeps its old data in the cache.
  if (isNotFound(trip.error)) return <TripNotFound />;
  if (trip.data)
    return <TripView detail={trip.data} partial={trip.isPlaceholderData} />;
  if (trip.isError)
    return (
      <section className={styles.page} aria-labelledby="trip-error-title">
        <PageTitle id="trip-error-title">{t("loadFailed")}</PageTitle>
        <LoadError
          message={t("loadFailedHint")}
          retryLabel={t("retry")}
          onRetry={() => void trip.refetch()}
        />
      </section>
    );
  return <TripPageSkeleton />;
}

interface ViewProps {
  detail: TripDetail;
  /** Only the list's data so far: no history, only the best option. */
  partial: boolean;
}

function TripView({ detail, partial }: ViewProps) {
  const t = useTranslations("trip");
  const server = useQuery(serverInfoQuery);
  const now = useNow();
  const { trip, cheapest, history } = detail;
  return (
    <article className={styles.page} aria-labelledby="trip-title">
      <TripHeader
        trip={trip}
        status={tripStatus(trip, now)}
        defaultInterval={server.data?.defaultCheckIntervalMinutes}
      />
      {trip.lastError && trip.status === "failed" && (
        <CheckFailure failure={trip.lastError} />
      )}
      <div className={styles.columns}>
        <Best trip={trip} report={detail.sources} now={now} />
        <section className={styles.card} aria-labelledby="history-title">
          <h2 id="history-title">{t("historyTitle")}</h2>
          {partial ? (
            <Skeleton className={styles.chartSkeleton} />
          ) : (
            <PriceChart
              points={history.map(({ checkedAt, price }) => ({
                at: new Date(checkedAt),
                amountMinor: price.amount,
              }))}
              currency={trip.currency}
            />
          )}
        </section>
      </div>
      {!partial && cheapest.length > 0 && (
        <Options options={cheapest} passengers={trip.passengers} now={now} />
      )}
      {!partial && (
        <SourceReport
          trip={trip}
          report={detail.sources}
          infos={server.data?.sources}
          now={now}
        />
      )}
      <TripChecks
        trip={trip}
        priceSource={server.data?.priceSource ?? true}
        checkNowGap={server.data?.checkNowGapMinutes}
        now={now}
      />
    </article>
  );
}

/**
 * The best price, or why there is none yet: no source prices the trip, or
 * the last check found only one way of it (or both, but none that fit).
 */
function Best({
  trip,
  report = [],
  now,
}: {
  trip: TripDetail["trip"];
  report: TripDetail["sources"];
  now: number;
}) {
  const t = useTranslations("trip.noPrices");
  if (trip.best)
    return (
      <BestPrice option={trip.best} passengers={trip.passengers} now={now} />
    );
  const why =
    trip.status === "no_source"
      ? "noSource"
      : (tripFound(report, trip.tripType === "one_way") ?? "none");
  return (
    <section className={styles.noPrices}>
      <h2>{t(`${why}.title`)}</h2>
      <p>{t(`${why}.body`)}</p>
    </section>
  );
}

function Options({
  options,
  passengers,
  now,
}: {
  options: PriceOption[];
  passengers: number;
  now: number;
}) {
  const t = useTranslations("trip");
  return (
    <section className={styles.card} aria-labelledby="options-title">
      <h2 id="options-title">{t("options")}</h2>
      <ol className={styles.options}>
        {options.map((option) => (
          <OptionRow
            key={[
              option.origin,
              option.destination,
              option.departureDate,
              option.returnOrigin,
              option.returnDate,
            ].join()}
            option={option}
            passengers={passengers}
            now={now}
          />
        ))}
      </ol>
    </section>
  );
}
