import { useState } from "react";
import { useTranslations } from "use-intl";
import type { Schemas } from "../../../../api";
import { useFormat } from "../../../../app/i18n/useFormat";
import { useLanguage } from "../../../../app/i18n/useLanguage";
import { Checkboxes } from "../../../../ui/Checkboxes";
import { Icon } from "../../../../ui/Icon";
import { chevronRight } from "../../../../ui/icons";
import { NumberField } from "../../../../ui/NumberField";
import { Select } from "../../../../ui/Select";
import { localWeek, weekdayIndex, type Weekday } from "../../filters";
import { useFilterSummary } from "../../useFilterSummary";
import type { useTripForm } from "../TripForm/useTripForm";
import styles from "./index.module.css";

type TripFormState = ReturnType<typeof useTripForm>;

interface Props {
  form: TripFormState;
  server: Schemas["ServerInfo"];
}

const ANY = "any";
// The field shows "6 hours" or "2 passengers" in the active language; NaN means emptied.
const HOURS: Intl.NumberFormatOptions = {
  style: "unit",
  unit: "hour",
  unitDisplay: "long",
  maximumFractionDigits: 1,
};
const orNull = (value: number) => (Number.isNaN(value) ? null : value);

/**
 * Stops, travel time, weekdays and passengers. Native `details`: closed
 * when nothing is set, its summary line saying what is.
 */
export function TripFilters({ form, server }: Props) {
  const t = useTranslations("filters");
  const summary = useFilterSummary()(form.values);
  const [initiallyOpen] = useState(summary !== null);
  return (
    <details
      className={styles.filters}
      open={initiallyOpen}
      aria-labelledby="filters-title"
    >
      <summary className={styles.summary}>
        <Icon path={chevronRight} />
        <span className={styles.heading}>
          <span id="filters-title" className={styles.title}>
            {t("title")}
          </span>
          {summary && <span className={styles.line}>{summary}</span>}
        </span>
      </summary>
      <div className={styles.fields}>
        <StopsField form={form} choices={server.stopChoices} />
        <NumberField
          label={t("travel")}
          description={t("travelHint")}
          value={
            form.values.maxTravelMinutes === null
              ? NaN
              : form.values.maxTravelMinutes / 60
          }
          onChange={(hours) => {
            const minutes = orNull(Math.round(hours * 60));
            form.change({ maxTravelMinutes: minutes });
          }}
          minValue={server.minTravelMinutes / 60}
          maxValue={server.maxTravelMinutes / 60}
          formatOptions={HOURS}
          validate={() => form.errorOf("travel")}
          validationBehavior="aria"
        />
        <WeekdayFields form={form} />
        <NumberField
          label={t("passengers")}
          description={t("passengersHint")}
          value={form.values.passengers ?? NaN}
          onChange={(passengers) => {
            form.change({ passengers: orNull(passengers) });
          }}
          minValue={1}
          maxValue={server.maxPassengers}
          validate={() => form.errorOf("passengers")}
          validationBehavior="aria"
        />
      </div>
    </details>
  );
}

function StopsField({
  form,
  choices,
}: {
  form: TripFormState;
  choices: readonly number[];
}) {
  const t = useTranslations("filters");
  const { maxStops } = form.values;
  return (
    <Select
      label={t("stops")}
      items={[
        { id: ANY, label: t("anyStops") },
        ...choices.map((count) => ({
          id: String(count),
          label: t("stopChoice", { count }),
        })),
      ]}
      selected={maxStops === null ? ANY : String(maxStops)}
      onSelect={(id) => {
        form.change({ maxStops: id === ANY ? null : Number(id) });
      }}
    />
  );
}

/** A box per day for leaving and for coming back, in the locale's week order. */
function WeekdayFields({ form }: { form: TripFormState }) {
  const t = useTranslations("filters");
  const format = useFormat();
  const { language } = useLanguage();
  const days = localWeek(language).map((day) => ({
    id: day,
    label: format.weekday(weekdayIndex(day)),
  }));
  const field = (key: "departureWeekdays" | "returnWeekdays") => ({
    items: days,
    value: form.values[key],
    onChange: (picked: Weekday[]) => {
      form.change({ [key]: picked });
    },
    inline: true,
  });
  return (
    <div className={styles.weekdays}>
      <Checkboxes legend={t("leaveOn")} {...field("departureWeekdays")} />
      {/* A one-way does not come back. */}
      {form.values.tripType !== "one_way" && (
        <Checkboxes legend={t("backOn")} {...field("returnWeekdays")} />
      )}
      <p className={styles.hint}>{t("anyDay")}</p>
    </div>
  );
}
