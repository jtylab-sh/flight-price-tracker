import { useTranslations } from "use-intl";
import { useFormat } from "../../../../app/i18n/useFormat";
import { daysBetween } from "../../../../lib/dates";
import { Icon } from "../../../../ui/Icon";
import { openInNew } from "../../../../ui/icons";
import { useTripText } from "../../useTripText";
import type { PriceOption } from "../../trips";
import styles from "./index.module.css";

/** One of the cheapest options, as a row of the options list. */
export function OptionRow({
  option,
  now,
}: {
  option: PriceOption;
  /** From `useNow`, for when the option was seen. */
  now: number;
}) {
  const t = useTranslations("trip");
  const text = useTripText();
  const format = useFormat();
  const dates = text.dates(option.departureDate, option.returnDate);
  const price = format.price(option.price.amount, option.price.currency);
  const days = daysBetween(option.departureDate, option.returnDate);

  return (
    <li className={styles.row}>
      <div className={styles.about}>
        <span className={styles.dates}>{dates}</span>
        <span>
          {text.details([
            text.length(days, days),
            t("airports", { from: option.origin, to: option.destination }),
            option.stopsOut === null ? null : text.stops(option.stopsOut),
            option.airlineName ?? option.airline,
            t("seen", {
              time: format.relativeTime(new Date(option.observedAt), now),
            }),
          ])}
        </span>
      </div>
      <span className={styles.price}>{price}</span>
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
