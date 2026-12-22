import { useTranslations } from "use-intl";
import { Icon } from "../../../../ui/Icon";
import {
  cloudOff,
  error,
  flightLand,
  pause,
  schedule,
  sync,
} from "../../../../ui/icons";
import type { TripStatus } from "../../trips";
import styles from "./index.module.css";

const ICONS = {
  checking: sync,
  paused: pause,
  noSource: cloudOff,
  failed: error,
  noPrices: schedule,
  over: flightLand,
} as const;

/** A small label for any state but "ok". */
export function TripState({ status }: { status: TripStatus }) {
  const t = useTranslations("trips.status");
  if (status === "ok") return null;
  return (
    <span className={styles.state} data-status={status}>
      <Icon path={ICONS[status]} />
      {t(status)}
    </span>
  );
}
