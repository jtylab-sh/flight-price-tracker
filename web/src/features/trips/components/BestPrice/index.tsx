import { useTranslations } from "use-intl";
import { useFormat } from "../../../../app/i18n/useFormat";
import { daysBetween } from "../../../../lib/dates";
import { Icon } from "../../../../ui/Icon";
import { flightLand, flightTakeoff, openInNew } from "../../../../ui/icons";
import { useSourceText } from "../../../sources/useSourceText";
import { useTripText } from "../../useTripText";
import type { PriceOption } from "../../trips";
import styles from "./index.module.css";

/** The headline of a trip: its cheapest option, each way in detail. */
export function BestPrice({
  option,
  passengers,
  now,
}: {
  option: PriceOption;
  /** The trip's party: above 1, what it pays shows under the price. */
  passengers: number;
  /** From `useNow`, for when the option was seen. */
  now: number;
}) {
  const t = useTranslations("trip");
  const text = useTripText();
  const format = useFormat();
  const sourceText = useSourceText();
  const days =
    option.returnDate === null
      ? null
      : daysBetween(option.departureDate, option.returnDate);
  const party = text.party(option.price, passengers);
  return (
    <section className={styles.best} aria-labelledby="best-title">
      <h2 id="best-title" className={styles.label}>
        {t("bestNow")}
      </h2>
      <p className={styles.amount}>
        {format.price(option.price.amount, option.price.currency)}
      </p>
      {party && <p className={styles.party}>{party}</p>}
      <p className={styles.dates}>
        {text.details([
          text.dates(option.departureDate, option.returnDate),
          text.length(days, days),
        ])}
      </p>
      <Legs option={option} />
      <p className={styles.seen}>{sourceText.seen(option, now)}</p>
      {option.bookingUrl && (
        <a
          className={styles.book}
          href={option.bookingUrl}
          target="_blank"
          rel="noopener noreferrer"
        >
          <Icon path={openInNew} />
          {t("book")}
        </a>
      )}
    </section>
  );
}

/** Each way: airports, stops and travel time, then the airline. */
function Legs({ option }: { option: PriceOption }) {
  const t = useTranslations("trip");
  const text = useTripText();
  const format = useFormat();
  const leg = (
    from: string,
    to: string,
    stops: number | null,
    minutes: number | null,
  ) =>
    text.details([
      t("airports", { from, to }),
      stops === null ? null : text.stops(stops),
      minutes === null ? null : format.duration(minutes),
    ]);
  const { origin, destination } = option;
  return (
    <dl className={styles.legs}>
      <dt>
        <Icon path={flightTakeoff} />
        {t("outbound")}
      </dt>
      <dd>
        {leg(origin, destination, option.stopsOut, option.durationOutMinutes)}
      </dd>
      <dt>
        <Icon path={flightLand} />
        {t("return")}
      </dt>
      <dd>
        {leg(destination, origin, option.stopsBack, option.durationBackMinutes)}
      </dd>
      {option.airline && (
        <>
          <dt>{t("airline")}</dt>
          <dd>{option.airlineName ?? option.airline}</dd>
        </>
      )}
    </dl>
  );
}
