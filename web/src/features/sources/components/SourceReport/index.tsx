import { useTranslations } from "use-intl";
import type { Schemas } from "../../../../api";
import {
  explainedSources,
  reportRows,
  showReport,
  type SourceInfo,
} from "../../sources";
import { useCheckText } from "../../useCheckText";
import { useSourceText } from "../../useSourceText";
import styles from "./index.module.css";

interface Props {
  trip: Schemas["Trip"];
  /** What each source did in the trip's last check; missing before it. */
  report: readonly Schemas["SourceCheck"][] | undefined;
  /** The server's sources; undefined until its answer arrives. */
  infos: readonly SourceInfo[] | undefined;
  /** From `useNow`. */
  now: number;
}

/**
 * The trip's price sources and what each did in the last check. Hidden on
 * a server with one source, whose name each option already shows.
 */
export function SourceReport({ trip, report = [], infos, now }: Props) {
  const t = useTranslations("sources");
  const text = useSourceText();
  const checkText = useCheckText();
  const oneWay = trip.tripType === "one_way";
  const rows = reportRows(report, trip.sources, infos, now, oneWay);
  if (!showReport(rows, infos)) return null;
  const context = {
    checkedAt: trip.lastCheckedAt,
    currency: trip.currency,
    now,
  };
  return (
    <section className={styles.card} aria-labelledby="sources-title">
      <h2 id="sources-title" className={styles.title}>
        {t("title")}
      </h2>
      <dl className={styles.rows}>
        {rows.map(({ source, state }) => (
          <div key={source} className={styles.row}>
            <dt className={styles.name}>{text.name(source)}</dt>
            <dd>{checkText(state, context)}</dd>
          </div>
        ))}
      </dl>
      <p className={styles.note}>
        {explainedSources(rows)
          .map((source) => t(`kinds.${source}`))
          .join(" ")}
      </p>
    </section>
  );
}
