import { useId } from "react";
import { useTranslations } from "use-intl";
import { useFormat } from "../../../../app/i18n/useFormat";
import { daysBetween } from "../../../../lib/dates";
import { NewTab } from "../../../../ui/ExternalLink";
import { Icon } from "../../../../ui/Icon";
import { flightLand, flightTakeoff, openInNew } from "../../../../ui/icons";
import { useSourceText } from "../../../sources/useSourceText";
import { optionLegs, tickets, wayStops } from "../../legs";
import { useTripText } from "../../useTripText";
import type { PriceOption } from "../../trips";
import styles from "./index.module.css";

/** One of the cheapest options, as a row of the options list. */
export function OptionRow({
  option,
  passengers,
  now,
  seen = true,
}: {
  option: PriceOption;
  /** The trip's party: above 1, what it pays shows under the price. */
  passengers: number;
  /** From `useNow`, for when the option was seen. */
  now: number;
  /** Say where and when it was seen; off where the page says it once. */
  seen?: boolean;
}) {
  const t = useTranslations("trip");
  const text = useTripText();
  const format = useFormat();
  const sourceText = useSourceText();
  const dates = text.dates(option.departureDate, option.returnDate);
  const price = format.price(option.price.amount, option.price.currency);
  const days =
    option.returnDate === null
      ? null
      : daysBetween(option.departureDate, option.returnDate);
  const party = text.party(option.price, passengers, true);
  const legs = optionLegs(option);
  const { out, back } = legs;
  // An open jaw's way back has airports of its own.
  const ways =
    back && (back.from !== out.to || back.to !== out.from)
      ? [out, back]
      : [out];
  const airlines = [...new Set([out.airline, back?.airline])].filter(
    (airline) => airline != null,
  );
  const split = tickets(option);
  const money = (amount: number) => format.price(amount, option.price.currency);

  return (
    <li className={styles.row}>
      <div className={styles.about}>
        <span className={styles.dates}>{dates}</span>
        <span>
          {text.details([
            text.length(days, days),
            format.list(
              ways.map(({ from, to }) => t("airports", { from, to })),
            ),
            ...wayStops(legs).map(({ way, stops }) =>
              way === "both"
                ? text.stops(stops)
                : t(`stopsWay.${way}`, { stops: text.stops(stops) }),
            ),
            // Ryanair's fares name it in their source already.
            option.source === "ryanair" ? null : format.list(airlines),
            split &&
              t("twoTicketsShort", {
                out: money(split.out.price.amount),
                back: money(split.back.price.amount),
              }),
            seen ? sourceText.seen(option, now) : null,
          ])}
        </span>
      </div>
      <span className={styles.price}>
        {price}
        {party && <span className={styles.party}>{party}</span>}
      </span>
      <span className={styles.links}>
        {split ? (
          <>
            <BookLink
              url={split.out.bookingUrl}
              icon={flightTakeoff}
              label={t("bookOutOption", {
                dates,
                price: money(split.out.price.amount),
              })}
            />
            <BookLink
              url={split.back.bookingUrl}
              icon={flightLand}
              label={t("bookBackOption", {
                dates,
                price: money(split.back.price.amount),
              })}
            />
          </>
        ) : (
          <BookLink
            url={option.bookingUrl}
            icon={openInNew}
            label={t("bookOption", { dates, price })}
          />
        )}
      </span>
    </li>
  );
}

function BookLink(props: { url: string | null; icon: string; label: string }) {
  const newTabId = useId();
  if (props.url === null) return null;
  return (
    <a
      className={styles.book}
      href={props.url}
      target="_blank"
      rel="noopener noreferrer"
      aria-label={props.label}
      aria-describedby={newTabId}
      title={props.label}
    >
      <Icon path={props.icon} />
      <NewTab id={newTabId} />
    </a>
  );
}
