import { useTranslations } from "use-intl";
import { useFormat } from "../../../../app/i18n/useFormat";
import { daysBetween } from "../../../../lib/dates";
import { NewTab } from "../../../../ui/ExternalLink";
import { Icon } from "../../../../ui/Icon";
import { flightLand, flightTakeoff, openInNew } from "../../../../ui/icons";
import { useSourceText } from "../../../sources/useSourceText";
import { optionLegs, tickets, type Leg } from "../../legs";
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
      <Booking option={option} />
    </section>
  );
}

/**
 * Each way: airports, stops and travel time, and the airline: on each way
 * when the way back names its own, else once for the ticket.
 */
function Legs({ option }: { option: PriceOption }) {
  const t = useTranslations("trip");
  const text = useTripText();
  const format = useFormat();
  const { out, back } = optionLegs(option);
  const perWay = back?.airline != null;
  const line = (leg: Leg) =>
    text.details([
      t("airports", { from: leg.from, to: leg.to }),
      leg.stops === null ? null : text.stops(leg.stops),
      leg.minutes === null ? null : format.duration(leg.minutes),
      perWay ? leg.airline : null,
    ]);
  return (
    <dl className={styles.legs}>
      <dt>
        <Icon path={flightTakeoff} />
        {t("outbound")}
      </dt>
      <dd>{line(out)}</dd>
      {back && (
        <>
          <dt>
            <Icon path={flightLand} />
            {t("return")}
          </dt>
          <dd>{line(back)}</dd>
        </>
      )}
      {!perWay && out.airline && (
        <>
          <dt>{t("airline")}</dt>
          <dd>{out.airline}</dd>
        </>
      )}
    </dl>
  );
}

/**
 * Where to book: one link for one ticket; for two separate tickets, what
 * each costs and a link for each, so nobody takes one for the whole trip.
 */
function Booking({ option }: { option: PriceOption }) {
  const t = useTranslations("trip");
  const format = useFormat();
  const split = tickets(option);
  const link = (url: string | null, label: string) =>
    url === null ? null : (
      <a
        className={styles.book}
        href={url}
        target="_blank"
        rel="noopener noreferrer"
      >
        <Icon path={openInNew} />
        {label}
        <NewTab />
      </a>
    );
  if (!split) return link(option.bookingUrl, t("book"));
  const out = format.price(split.out.price.amount, split.out.price.currency);
  const back = format.price(split.back.price.amount, split.back.price.currency);
  return (
    <>
      <p className={styles.tickets}>{t("twoTickets", { out, back })}</p>
      <div className={styles.links}>
        {link(split.out.bookingUrl, t("bookOut", { price: out }))}
        {link(split.back.bookingUrl, t("bookBack", { price: back }))}
      </div>
    </>
  );
}
