import { Link } from "react-router";
import { useTranslations } from "use-intl";
import { useFormat } from "../../../../app/i18n/useFormat";
import { Icon } from "../../../../ui/Icon";
import { arrowBack } from "../../../../ui/icons";
import { PageTitle } from "../../../../ui/PageTitle";
import { notifyOff } from "../../notify";
import type { Trip, TripStatus } from "../../trips";
import { useFilterSummary } from "../../useFilterSummary";
import { useTripText } from "../../useTripText";
import { TripState } from "../TripState";
import styles from "./index.module.css";

interface Props {
  trip: Trip;
  status: TripStatus;
  /** Undefined while the server's settings load. */
  defaultInterval: number | undefined;
}

/** A trip page's title and the facts of its search, its filters among them. */
export function TripHeader({ trip, status, defaultInterval }: Props) {
  const t = useTranslations("trip");
  const text = useTripText();
  const format = useFormat();
  const filters = useFilterSummary()(trip);
  const route = text.tripRoute(trip);
  const length = text.length(trip.minStayDays, trip.maxStayDays);
  const interval = trip.checkIntervalMinutes ?? defaultInterval;
  const off = notifyOff(trip);
  return (
    <header className={styles.header}>
      <Link to="/trips" className={styles.back}>
        <Icon path={arrowBack} />
        {t("back")}
      </Link>
      <div className={styles.title}>
        <PageTitle id="trip-title">{trip.name ?? route}</PageTitle>
        <TripState status={status} />
      </div>
      <ul className={styles.facts}>
        {trip.name && <li>{route}</li>}
        <li>{text.window(trip)}</li>
        {length && <li>{length}</li>}
        {filters && <li>{filters}</li>}
        {interval !== undefined && (
          <li>{t("every", { duration: format.duration(interval, "long") })}</li>
        )}
        {off && <li>{t("notifyOff", { what: off })}</li>}
      </ul>
    </header>
  );
}
