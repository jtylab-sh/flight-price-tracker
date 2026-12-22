import { useTranslations } from "use-intl";
import { useFormat } from "../../../../app/i18n/useFormat";
import { daysBetween } from "../../../../lib/dates";
import { Icon } from "../../../../ui/Icon";
import { openInNew } from "../../../../ui/icons";
import { isPair } from "../../../sources/sources";
import { useSourceText } from "../../../sources/useSourceText";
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

  return (
    <li className={styles.row}>
      <div className={styles.about}>
        <span className={styles.dates}>{dates}</span>
        <span>
          {text.details([
            text.length(days, days),
            t("airports", { from: option.origin, to: option.destination }),
            option.stopsOut === null ? null : text.stops(option.stopsOut),
            // A paired round trip names Ryanair in its source already.
            isPair(option) ? null : (option.airlineName ?? option.airline),
            seen ? sourceText.seen(option, now) : null,
          ])}
        </span>
      </div>
      <span className={styles.price}>
        {price}
        {party && <span className={styles.party}>{party}</span>}
      </span>
      {option.bookingUrl && (
        <a
          className={styles.book}
          href={option.bookingUrl}
          target="_blank"
          rel="noopener noreferrer"
          aria-label={t("bookOption", { dates, price })}
        >
          <Icon path={openInNew} />
        </a>
      )}
    </li>
  );
}
