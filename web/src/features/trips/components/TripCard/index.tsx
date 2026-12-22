import { Link } from "react-router";
import { useTranslations } from "use-intl";
import { useFormat } from "../../../../app/i18n/useFormat";
import type { Trip, TripStatus } from "../../trips";
import { useTripText } from "../../useTripText";
import { TripState } from "../TripState";
import styles from "./index.module.css";

interface Props {
  trip: Trip;
  status: TripStatus;
  /** From `useNow`, for when it was and will be checked. */
  now: number;
  /** The user shows intent to open it: start loading the trip. */
  onIntent: () => void;
  /** The pointer or the focus left it. */
  onLeave: () => void;
}

/** One trip in the list; the whole card opens it. */
export function TripCard({ trip, status, now, onIntent, onLeave }: Props) {
  const t = useTranslations("trips");
  const text = useTripText();
  const format = useFormat();
  const route = text.route(trip.origins, trip.destinations);
  return (
    <article className={styles.card}>
      <div className={styles.about}>
        <h2 className={styles.title}>
          <Link
            to={`/trips/${String(trip.id)}`}
            className={styles.link}
            onPointerEnter={onIntent}
            onFocus={onIntent}
            onPointerLeave={onLeave}
            onBlur={onLeave}
            onTouchStart={onIntent}
          >
            {trip.name ?? route}
          </Link>
        </h2>
        {trip.name && <p>{route}</p>}
        <p>
          {text.details([
            text.window(trip.earliestDeparture, trip.latestReturn),
            text.length(trip.minStayDays, trip.maxStayDays),
          ])}
        </p>
      </div>
      <div className={styles.price}>
        {trip.best && (
          <>
            <span className={styles.priceLabel}>{t("bestNow")}</span>
            <span className={styles.amount}>
              {format.price(trip.best.price.amount, trip.best.price.currency)}
            </span>
            {trip.passengers > 1 && (
              <span className={styles.priceLabel}>{t("perPerson")}</span>
            )}
          </>
        )}
      </div>
      <div className={styles.footer}>
        <TripState status={status} />
        <span>
          {trip.lastCheckedAt
            ? t("checked", {
                time: format.relativeTime(new Date(trip.lastCheckedAt), now),
              })
            : trip.nextCheckAt
              ? t("firstCheck", {
                  time: format.relativeTime(new Date(trip.nextCheckAt), now),
                })
              : t("notChecked")}
        </span>
      </div>
    </article>
  );
}
