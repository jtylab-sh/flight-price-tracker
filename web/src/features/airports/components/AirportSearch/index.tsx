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
  /** Another object after each Save: text left here at one is an airport nobody picked. */
  submitted: object | null;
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
  submitted,
}: Props) {
  const t = useTranslations("airports");
  const [query, setQuery] = useState("");
  // Said on Save, and not while the text is typed again.
  const [typedAfter, setTypedAfter] = useState(submitted);
  const problem =
    query !== "" && submitted !== typedAfter ? t("notPicked") : error;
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
      onInputChange={(text) => {
        setQuery(text);
        setTypedAfter(submitted);
      }}
      value={null}
      onChange={(code) => {
        // Null when the list closes without a pick: the text stays.
        if (code === null) return;
        onAdd(String(code));
        setQuery("");
      }}
      // Only typed text can fail to match. Empty, the list has nothing to
      // show and closes, also right after a pick clears the text.
      allowsEmptyCollection={query.trim() !== ""}
      isInvalid={problem !== null}
      validationBehavior="aria"
    >
      <Label className={styles.label}>{label}</Label>
      <Input
        ref={inputRef}
        className={styles.input}
        placeholder={t("placeholder")}
        // With text left in the field React Aria opens the list again.
        onKeyDown={(event) => {
          if (event.key === "Escape") setQuery("");
        }}
      />
      {description && (
        <Text slot="description" className={styles.description}>
          {description}
        </Text>
      )}
      <FieldError className={styles.error}>{problem}</FieldError>
      <Popover>
        <ListBox
          className={styles.list}
          renderEmptyState={() => (
            <p className={styles.empty}>{data ? t("noMatch") : t("loading")}</p>
          )}
        >
          {(airport: Airport) => (
            // The list keys each option by the id on this element. Without
            // it, options are matched by position, and the next letter
            // gives a mounted option another airport's id, which React Aria
            // refuses ("Cannot change the id of an item").
            <AirportOption id={airport.code} airport={airport} />
          )}
        </ListBox>
      </Popover>
    </ComboBox>
  );
}
