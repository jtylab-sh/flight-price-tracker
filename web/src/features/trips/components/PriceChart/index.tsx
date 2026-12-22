import { useTranslations } from "use-intl";
import { useFormat } from "../../../../app/i18n/useFormat";
import { minorPerMajor } from "../../../../lib/format";
import { chartGeometry, type Box, type PricePoint } from "./scale";
import styles from "./index.module.css";

interface Props {
  /** Best price at each check, oldest first. */
  points: readonly { at: Date; amountMinor: number }[];
  currency: string;
}

const DAY: Intl.DateTimeFormatOptions = { day: "numeric", month: "short" };

/**
 * The best price over time as a step line, dots on each new low. Its numbers
 * are in the caption and in a table, so the drawing itself is decorative.
 */
export function PriceChart({ points, currency }: Props) {
  const t = useTranslations("trip");
  const format = useFormat();
  const first = points[0];
  const last = points.at(-1);
  if (!first || !last)
    return <p className={styles.empty}>{t("historyEmpty")}</p>;

  const amounts = points.map(({ amountMinor }) => amountMinor);
  const money = (amount: number) => format.price(amount, currency);
  return (
    <figure className={styles.figure}>
      <figcaption className={styles.caption}>
        {t("historySummary", {
          count: points.length,
          since: format.date(first.at),
          lowest: money(Math.min(...amounts)),
          highest: money(Math.max(...amounts)),
          current: money(last.amountMinor),
        })}
      </figcaption>
      <ChartDrawing
        points={points.map(({ at, amountMinor }) => ({
          at: at.getTime(),
          amount: amountMinor,
        }))}
        minStep={minorPerMajor(currency)}
        money={money}
        firstLabel={format.date(first.at, DAY)}
        lastLabel={format.date(last.at, DAY)}
      />
      <HistoryTable points={points} money={money} />
    </figure>
  );
}

function HistoryTable({
  points,
  money,
}: Pick<Props, "points"> & { money: (amount: number) => string }) {
  const t = useTranslations("trip");
  const format = useFormat();
  return (
    <details className={styles.details}>
      <summary className={styles.toggle}>{t("historyTable")}</summary>
      <table className={styles.table}>
        <thead>
          <tr>
            <th scope="col">{t("historyChecked")}</th>
            <th scope="col">{t("historyPrice")}</th>
          </tr>
        </thead>
        <tbody>
          {points.map(({ at, amountMinor }) => (
            <tr key={at.getTime()}>
              <td>
                {format.date(at, { dateStyle: "medium", timeStyle: "short" })}
              </td>
              <td>{money(amountMinor)}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </details>
  );
}

// The drawing's own units: it stretches to the plot, whose labels are
// HTML, so their text keeps its size on every screen.
const BOX: Box = {
  width: 100,
  height: 100,
  left: 0,
  right: 0,
  top: 0,
  bottom: 0,
};

interface DrawingProps {
  points: readonly PricePoint[];
  minStep: number;
  money: (amount: number) => string;
  firstLabel: string;
  lastLabel: string;
}

/** The chart; hidden from assistive tech, which gets the caption and table. */
function ChartDrawing({
  points,
  minStep,
  money,
  firstLabel,
  lastLabel,
}: DrawingProps) {
  const geometry = chartGeometry(points, BOX, minStep);
  return (
    <div className={styles.chart} aria-hidden="true">
      <ol className={styles.ticks}>
        {geometry.ticks.toReversed().map(({ value }) => (
          <li key={value}>{money(value)}</li>
        ))}
      </ol>
      <div className={styles.plot}>
        <svg viewBox="0 0 100 100" preserveAspectRatio="none">
          {geometry.ticks.map(({ value, y }) => (
            <line
              key={value}
              className={styles.grid}
              x1={0}
              x2={100}
              y1={y}
              y2={y}
              vectorEffect="non-scaling-stroke"
            />
          ))}
          <path className={styles.area} d={geometry.area} />
          <path
            className={styles.line}
            d={geometry.line}
            vectorEffect="non-scaling-stroke"
          />
        </svg>
        {geometry.lows.map(({ index, x, y }) => (
          <span
            key={index}
            className={styles.low}
            style={{ left: `${String(x)}%`, top: `${String(y)}%` }}
          />
        ))}
      </div>
      <p className={styles.days}>
        <span>{firstLabel}</span>
        <span>{lastLabel}</span>
      </p>
    </div>
  );
}
