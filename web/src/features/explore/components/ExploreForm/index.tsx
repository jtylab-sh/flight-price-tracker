import { useState } from "react";
import { useTranslations } from "use-intl";
import type { Schemas } from "../../../../api";
import { useFormat } from "../../../../app/i18n/useFormat";
import { dayToDate } from "../../../../lib/dates";
import { Checkboxes } from "../../../../ui/Checkboxes";
import { FormError } from "../../../../ui/FormError";
import { NumberField } from "../../../../ui/NumberField";
import { Select } from "../../../../ui/Select";
import { AirportPicker } from "../../../airports/components/AirportPicker";
import { TripLengthFields } from "../../../trips/components/TripLengthFields";
import { changeStay, monthChoices, type ExploreSearch } from "../../search";
import styles from "./index.module.css";

interface Props {
  search: ExploreSearch;
  /** A new search. */
  change: (change: Partial<ExploreSearch>) => Promise<void>;
  /** A number field's change, searched once the changes settle. */
  adjust: (change: Partial<ExploreSearch>) => void;
  /** Part of the address could not be used. */
  bad: boolean;
  server: Schemas["ServerInfo"];
  /** UTC, ISO: which months can be searched. */
  today: string;
}

const MONTH: Intl.DateTimeFormatOptions = { month: "long", year: "numeric" };
const DIRECT = "direct";

/**
 * Where from, when, how long, how much and how: each change is a new
 * search, and a new history entry; the number fields' changes wait until
 * they settle (arrow keys step them).
 */
export function ExploreForm(props: Props) {
  const { search, change, adjust, server } = props;
  const t = useTranslations("explore");
  const tTrips = useTranslations("trips");
  const tFilters = useTranslations("filters");
  const format = useFormat();
  const months = monthChoices(props.today, server).map((month) => ({
    id: month,
    label: format.date(dayToDate(`${month}-01`), MONTH),
  }));
  const currency = server.defaultCurrency;
  const [full, setFull] = useState(false);
  return (
    <div className={styles.form} role="search" aria-label={t("title")}>
      {props.bad && (
        <div className={styles.wide}>
          <FormError>{t("badAddress")}</FormError>
        </div>
      )}
      <div className={styles.wide}>
        <AirportPicker
          label={t("from")}
          value={search.origins}
          onChange={(origins) => {
            // Stopped at the limit, as the server would refuse more.
            const over = origins.length > server.maxAirportPairs;
            setFull(over);
            if (!over) void change({ origins });
          }}
          error={
            full ? t("tooManyOrigins", { max: server.maxAirportPairs }) : null
          }
          withLocation
        />
      </div>
      <Select
        label={t("month")}
        items={months}
        selected={search.month}
        onSelect={(month) => {
          void change({ month });
        }}
      />
      <NumberField
        label={t("maxPrice")}
        description={t("maxPriceHint")}
        value={search.maxPrice ?? NaN}
        onChange={(price) => {
          adjust({ maxPrice: Number.isNaN(price) ? null : price });
        }}
        minValue={1}
        formatOptions={{
          style: "currency",
          currency,
          maximumFractionDigits: 0,
        }}
      />
      <div className={styles.wide}>
        <TripLengthFields
          minDays={search.minDays}
          maxDays={search.maxDays}
          onChange={(min, max) => {
            adjust(changeStay(search, min, max));
          }}
          maxStay={server.maxStayDays}
          minError={null}
          maxError={null}
        />
      </div>
      <Checkboxes
        legend={tFilters("stops")}
        items={[{ id: DIRECT, label: tTrips("stops", { count: 0 }) }]}
        value={search.direct ? [DIRECT] : []}
        onChange={(chosen) => {
          void change({ direct: chosen.includes(DIRECT) });
        }}
        inline
      />
    </div>
  );
}
