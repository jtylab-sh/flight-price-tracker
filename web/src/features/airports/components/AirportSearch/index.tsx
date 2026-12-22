import { useState, type Ref } from "react";
import {
  ComboBox,
  FieldError,
  Input,
  Label,
  ListBox,
  Text,
} from "react-aria-components";
import { useTranslations } from "use-intl";
import { Popover } from "../../../../ui/Popover";
import type { Airport, AirportData } from "../../airports";
import { searchAirports } from "../../search";
import { AirportOption } from "../AirportOption";
import styles from "./index.module.css";

const RESULTS = 8;

interface Props {
  label: string;
  /** Undefined while the list loads. */
  data: AirportData | undefined;
  /** Codes already picked, left out of the results. */
  exclude: readonly string[];
  onAdd: (code: string) => void;
  inputRef?: Ref<HTMLInputElement>;
  /** A line under the field. */
  description?: string | undefined;
  /** Why the picked airports are not accepted, shown under the field. */
  error?: string | null;
}

/** The text field of the picker: each pick adds an airport and clears it. */
export function AirportSearch({
  label,
  data,
  exclude,
  onAdd,
  inputRef,
  description,
  error = null,
}: Props) {
  const t = useTranslations("airports");
  const [query, setQuery] = useState("");
  const results = data
    ? searchAirports(data.searchIndex, query, RESULTS + exclude.length)
        .filter(({ code }) => !exclude.includes(code))
        .slice(0, RESULTS)
    : [];

  return (
    <ComboBox
      className={styles.search}
      items={results}
      inputValue={query}
      onInputChange={setQuery}
      value={null}
      onChange={(code) => {
        if (code === null) return;
        onAdd(String(code));
        setQuery("");
      }}
      // Only typed text can fail to match. Empty, the list has nothing to
      // show and closes, also right after a pick clears the text.
      allowsEmptyCollection={query.trim() !== ""}
      isInvalid={error !== null}
      validationBehavior="aria"
    >
      <Label className={styles.label}>{label}</Label>
      <Input
        ref={inputRef}
        className={styles.input}
        placeholder={t("placeholder")}
      />
      {description && (
        <Text slot="description" className={styles.description}>
          {description}
        </Text>
      )}
      <FieldError className={styles.error}>{error}</FieldError>
      <Popover>
        <ListBox
          className={styles.list}
          renderEmptyState={() => (
            <p className={styles.empty}>{data ? t("noMatch") : t("loading")}</p>
          )}
        >
          {(airport: Airport) => <AirportOption airport={airport} />}
        </ListBox>
      </Popover>
    </ComboBox>
  );
}
