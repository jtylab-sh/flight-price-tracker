import { useQuery } from "@tanstack/react-query";
import { useState, type RefObject } from "react";
import { useTranslations } from "use-intl";
import { Status } from "../../../../ui/Status";
import { TextField } from "../../../../ui/TextField";
import {
  airlineOption,
  airlinesQuery,
  matchAirlines,
  type Airline,
} from "../../airlines";
import styles from "./index.module.css";

/** Matches shown at once; more ask for more letters. */
const SHOWN = 8;

interface Props {
  /** Codes already blocked: not offered again. */
  blocked: readonly string[];
  onAdd: (code: string) => void;
  /** A save is under way: adds wait for it, so none is lost. */
  isPending: boolean;
  inputRef: RefObject<HTMLInputElement | null>;
}

/**
 * A box to block an airline by name or code, with the matches as buttons
 * under it: the same in every browser, and announced as they change. Enter
 * takes the only match. The airline list downloads when the box is first
 * used.
 */
export function AirlineSearch({ blocked, onAdd, isPending, inputRef }: Props) {
  const t = useTranslations("airlines");
  const [used, setUsed] = useState(false);
  const airlines = useQuery({ ...airlinesQuery, enabled: used });
  const [text, setText] = useState("");
  const matches = matchAirlines(airlines.data ?? [], text, blocked);
  const add = (code: string) => {
    if (isPending) return;
    setText("");
    inputRef.current?.focus();
    onAdd(code);
  };
  const status = () => {
    if (text.trim() === "") return "";
    if (airlines.isError) return t("listFailed");
    if (!airlines.data) return t("loading");
    if (matches.length === 0) return t("noMatch");
    const count = matches.length;
    return count > SHOWN
      ? t("tooMany", { count, shown: SHOWN })
      : t("matches", { count });
  };
  return (
    <form
      className={styles.search}
      onSubmit={(event) => {
        event.preventDefault();
        const [only] = matches;
        if (only && matches.length === 1) add(only.code);
      }}
    >
      <TextField
        label={t("search")}
        placeholder={t("placeholder")}
        inputRef={inputRef}
        value={text}
        onFocus={() => {
          setUsed(true);
        }}
        onChange={setText}
        autoComplete="off"
      />
      <div className={styles.status}>
        <Status>{status()}</Status>
      </div>
      {matches.length > 0 && (
        <ul className={styles.matches} aria-label={t("matchList")}>
          {matches.slice(0, SHOWN).map((airline) => (
            <li key={airline.code}>
              <Match airline={airline} isPending={isPending} onAdd={add} />
            </li>
          ))}
        </ul>
      )}
    </form>
  );
}

/** One match; a press blocks it, unless a save is under way. */
function Match({
  airline,
  isPending,
  onAdd,
}: {
  airline: Airline;
  isPending: boolean;
  onAdd: (code: string) => void;
}) {
  return (
    <button
      type="button"
      className={styles.match}
      aria-disabled={isPending || undefined}
      onClick={() => {
        onAdd(airline.code);
      }}
    >
      {airlineOption(airline)}
    </button>
  );
}
