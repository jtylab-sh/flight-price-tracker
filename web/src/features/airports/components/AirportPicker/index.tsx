import { useRef } from "react";
import { Button } from "react-aria-components";
import { useTranslations } from "use-intl";
import { Chips } from "../../../../ui/Chips";
import { useAirports } from "../../useAirports";
import { AirportSearch } from "../AirportSearch";
import { NearbyAirports } from "../NearbyAirports";
import styles from "./index.module.css";

interface Props {
  label: string;
  /** IATA codes, in the order they were picked. */
  value: readonly string[];
  onChange: (codes: string[]) => void;
  /** A line under the field. */
  description?: string;
  /** Offer "Use my location", for origins. */
  withLocation?: boolean;
  /** Why the picked airports are not accepted. */
  error?: string | null;
  /** Another object after each Save: text left in the box at one is an error too. */
  submitted?: object | null;
}

/**
 * Picks one or more airports: type to search, chosen ones show as removable
 * chips. The airport list downloads when the picker first mounts.
 */
export function AirportPicker({
  label,
  value,
  onChange,
  description,
  withLocation = false,
  error = null,
  submitted = null,
}: Props) {
  const t = useTranslations("airports");
  const { data, isError, refetch } = useAirports();
  const input = useRef<HTMLInputElement>(null);
  const add = (codes: readonly string[]) => {
    onChange([...new Set([...value, ...codes])]);
  };

  return (
    <div className={styles.picker}>
      <AirportSearch
        label={label}
        data={data}
        exclude={value}
        inputRef={input}
        description={description}
        error={error}
        submitted={submitted}
        onAdd={(code) => {
          add([code]);
        }}
      />
      {isError && (
        <p className={styles.error} role="alert">
          {t("loadFailed")}{" "}
          <Button
            className={styles.retry}
            onPress={() => {
              // The button goes with the message.
              input.current?.focus();
              void refetch();
            }}
          >
            {t("retry")}
          </Button>
        </p>
      )}
      <div className={styles.chips}>
        <Chips
          label={t("selected", { field: label })}
          items={value.map((code) => ({
            id: code,
            label: code,
            removeLabel: t("remove", {
              airport: [code, data?.byCode.get(code)?.name].join(" ").trim(),
            }),
          }))}
          onRemove={(removed) => {
            const rest = value.filter((code) => code !== removed);
            onChange(rest);
            // The last chip takes the chip list with it; keep the focus in the picker.
            if (rest.length === 0) input.current?.focus();
          }}
        />
        {withLocation && (
          <NearbyAirports airports={data?.airports} onAdd={add} />
        )}
      </div>
    </div>
  );
}
