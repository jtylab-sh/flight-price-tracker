import { Button } from "react-aria-components";
import { useLocation, useNavigate } from "react-router";
import { useTranslations } from "use-intl";
import { useFormat } from "../../../../app/i18n/useFormat";
import { useLanguage } from "../../../../app/i18n/useLanguage";
import { ButtonLink } from "../../../../ui/ButtonLink";
import { dayToDate } from "../../../../lib/dates";
import { cityName, type Airport } from "../../../airports/airports";
import { OptionRow } from "../../../trips/components/OptionRow";
import type { TripStart } from "../../../trips/form";
import type { PriceOption } from "../../../trips/trips";
import { useTripText } from "../../../trips/useTripText";
import { tripValues, writeSearch, type ExploreSearch } from "../../search";
import styles from "./index.module.css";

interface Props {
  /** Cheapest first, one per destination. */
  options: readonly PriceOption[];
  /** With the number fields' changes still settling. */
  search: ExploreSearch;
  /** Searches those changes, so the address has them before leaving. */
  flush: () => Promise<void>;
  byCode: ReadonlyMap<string, Airport> | undefined;
  highlighted: string | null;
  chosen: string | null;
  onHighlight: (code: string | null) => void;
  onChoose: (code: string | null) => void;
  /** A newer search is on its way: these are the last one's. */
  busy: boolean;
  today: string;
  /** From `useNow`. */
  now: number;
}

const DAY: Intl.DateTimeFormatOptions = { dateStyle: "medium" };

/** The row of a destination, for scrolling to it from the globe. */
export const rowId = (code: string) => `destination-${code}`;

/**
 * The ranking: the way to every destination by keyboard and screen reader.
 * Pointing at or focusing a row lights up its marker; choosing it shows
 * the fare and the button that makes it a trip.
 */
export function DestinationList(props: Props) {
  const t = useTranslations("explore");
  const format = useFormat();
  const { options, now } = props;
  // When we asked Travelpayouts: the oldest answer's time. The fares
  // themselves are older, as the note says.
  const asked = Math.min(...options.map((o) => Date.parse(o.observedAt)));
  return (
    <section
      className={styles.results}
      aria-labelledby="explore-results"
      aria-busy={props.busy}
    >
      <h2 id="explore-results" className={styles.heading}>
        {t("ranking")}
      </h2>
      <p className={styles.note}>
        {t("honest", {
          when: now - asked < 60_000 ? "now" : "past",
          time: format.relativeTime(new Date(asked), now),
        })}
      </p>
      <ol className={styles.list}>
        {options.map((option, index) => (
          <Destination
            key={option.destination}
            option={option}
            rank={index + 1}
            {...props}
          />
        ))}
      </ol>
    </section>
  );
}

function Destination({
  option,
  rank,
  ...props
}: Props & { option: PriceOption; rank: number }) {
  const t = useTranslations("explore");
  const format = useFormat();
  const { language } = useLanguage();
  const text = useTripText();
  const location = useLocation();
  const navigate = useNavigate();
  const code = option.destination;
  const airport = props.byCode?.get(code);
  const open = props.chosen === code;
  const trip = tripValues(code, props.search, props.today);
  const start: TripStart = {
    trip,
    // The search as it will be once flushed.
    cancelTo: `${location.pathname}?${writeSearch(props.search).toString()}`,
  };
  return (
    <li
      id={rowId(code)}
      className={styles.row}
      data-highlighted={props.highlighted === code || undefined}
    >
      <Button
        className={styles.choose}
        aria-expanded={open}
        aria-controls={open ? `${rowId(code)}-fare` : undefined}
        onPress={() => {
          props.onChoose(open ? null : code);
        }}
        onHoverStart={() => {
          props.onHighlight(code);
        }}
        onHoverEnd={() => {
          props.onHighlight(null);
        }}
        onFocus={() => {
          props.onHighlight(code);
        }}
        onBlur={() => {
          props.onHighlight(null);
        }}
      >
        <span className={styles.rank}>{rank}</span>
        <span className={styles.place}>
          <span className={styles.city}>
            {airport ? cityName(airport, language) : code}
          </span>
          <span>
            {text.details([
              airport ? format.region(airport.country) : null,
              code,
              option.stopsOut === null ? null : text.stops(option.stopsOut),
            ])}
          </span>
        </span>
        <span className={styles.price}>
          {format.price(option.price.amount, option.price.currency)}
        </span>
      </Button>
      {open && (
        <div id={`${rowId(code)}-fare`} className={styles.fare}>
          <ul className={styles.option}>
            <OptionRow
              option={option}
              passengers={1}
              now={props.now}
              seen={false}
            />
          </ul>
          <p className={styles.note}>
            {t("trackHint", {
              start: format.date(dayToDate(trip.windowStart), DAY),
              end: format.date(dayToDate(trip.windowEnd), DAY),
            })}
          </p>
          <ButtonLink
            to="/trips/new"
            state={start}
            onClick={(event) => {
              // A new tab or window opens Add trip as it is.
              if (event.metaKey || event.ctrlKey || event.shiftKey) return;
              event.preventDefault();
              void (async () => {
                await props.flush();
                await navigate("/trips/new", { state: start });
              })();
            }}
          >
            {t("track")}
          </ButtonLink>
        </div>
      )}
    </li>
  );
}
