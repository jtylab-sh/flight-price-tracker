import { useTranslations } from "use-intl";
import type { Schemas } from "../../../../api";
import { RadioGroup } from "../../../../ui/RadioGroup";
import { AirportPicker } from "../../../airports/components/AirportPicker";
import { pricesOpenJaws } from "../../../sources/sources";
import type { TripType } from "../../form";
import { backTo } from "../../tripTypes";
import type { useTripForm } from "../TripForm/useTripForm";
import styles from "./index.module.css";

type TripFormState = ReturnType<typeof useTripForm>;

interface Props {
  form: TripFormState;
  /** An edited trip's saved type: changing it starts the search over. */
  savedType?: TripType;
  /** The server's sources: without one for open jaws, the choice says so. */
  sources: Schemas["SourceInfo"][];
}

type AirportField =
  "origins" | "destinations" | "returnOrigins" | "returnDestinations";

const TYPES: TripType[] = ["round_trip", "one_way", "open_jaw"];

/**
 * The kind of trip, then its airports: where it leaves from and goes to,
 * and for an open jaw where its way back leaves from and lands.
 */
export function TripRoute({ form, savedType, sources }: Props) {
  const t = useTranslations("tripForm");
  const { values } = form;
  const retyped = savedType !== undefined && values.tripType !== savedType;
  const openJawHint = pricesOpenJaws(sources)
    ? t("openJawHint")
    : t("problems.no_price_source");
  const picker = (field: AirportField) => ({
    label: t(field),
    value: values[field],
    onChange: (codes: string[]) => {
      form.change({ [field]: codes });
    },
    error: form.errorOf(field),
    isSubmitted: form.isSubmitted,
  });
  return (
    <>
      <RadioGroup
        label={t("tripType")}
        items={TYPES.map((id) => ({
          id,
          label: t(`types.${id}`),
          hint: id === "open_jaw" ? openJawHint : null,
        }))}
        value={values.tripType}
        onChange={(tripType) => {
          form.change({ tripType });
        }}
        error={form.errorOf("tripType")}
      />
      {savedType !== undefined && (
        <p className={styles.note} role="status">
          {retyped ? t("restartsType") : ""}
        </p>
      )}
      <AirportPicker {...picker("origins")} withLocation />
      <AirportPicker {...picker("destinations")} />
      {values.tripType === "open_jaw" && (
        <>
          <AirportPicker {...picker("returnOrigins")} />
          <AirportPicker
            {...picker("returnDestinations")}
            description={t("returnDestinationsHint")}
            value={backTo(values)}
          />
        </>
      )}
    </>
  );
}
