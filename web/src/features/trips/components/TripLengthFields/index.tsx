import { useTranslations } from "use-intl";
import { NumberField } from "../../../../ui/NumberField";
import styles from "./index.module.css";

interface Props {
  minDays: number | null;
  maxDays: number | null;
  onChange: (minDays: number | null, maxDays: number | null) => void;
  /** The longest stay the server allows. */
  maxStay: number;
  minError: string | null;
  maxError: string | null;
}

// The field shows "5 days" in the active language; NaN means emptied.
const DAYS: Intl.NumberFormatOptions = {
  style: "unit",
  unit: "day",
  unitDisplay: "long",
};
const orNull = (value: number) => (Number.isNaN(value) ? null : value);

/** The shortest and the longest stay, in days. */
export function TripLengthFields(props: Props) {
  const t = useTranslations("tripForm");
  const { minDays, maxDays } = props;
  return (
    <fieldset className={styles.group}>
      <legend className={styles.legend}>{t("length")}</legend>
      <NumberField
        label={t("minDays")}
        value={minDays ?? NaN}
        onChange={(value) => {
          props.onChange(orNull(value), maxDays);
        }}
        minValue={1}
        maxValue={props.maxStay}
        formatOptions={DAYS}
        validate={() => props.minError}
        validationBehavior="aria"
      />
      <NumberField
        label={t("maxDays")}
        value={maxDays ?? NaN}
        onChange={(value) => {
          props.onChange(minDays, orNull(value));
        }}
        minValue={1}
        maxValue={props.maxStay}
        formatOptions={DAYS}
        validate={() => props.maxError}
        validationBehavior="aria"
      />
    </fieldset>
  );
}
