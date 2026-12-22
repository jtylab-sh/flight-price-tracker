import { useId } from "react";
import { useTranslations } from "use-intl";
import { Icon } from "../../../../ui/Icon";
import { check } from "../../../../ui/icons";
import type { Source, SourceInfo } from "../../sources";
import { useSourceText } from "../../useSourceText";
import styles from "./index.module.css";

interface Props {
  items: readonly SourceInfo[];
  value: Source[];
  onChange: (sources: Source[]) => void;
  error: string | null;
}

/**
 * A box per source, each with its limit when it has one. Native
 * checkboxes: the browser's own control costs no script.
 */
export function SourceChoices({ items, value, onChange, error }: Props) {
  const t = useTranslations("tripForm");
  const sourcesT = useTranslations("sources");
  const text = useSourceText();
  const id = useId();
  const toggle = (source: Source, on: boolean) => {
    const picked = on ? [...value, source] : value.filter((s) => s !== source);
    // The server's order, whatever the order of the clicks.
    onChange(
      items.map((info) => info.source).filter((s) => picked.includes(s)),
    );
  };
  return (
    <fieldset className={styles.group}>
      <legend className={styles.legend}>{t("sourcesPick")}</legend>
      {items.map((info) => {
        const hint = info.configured
          ? text.limit(info)
          : sourcesT("check.notSetUp");
        const hintId = `${id}-${info.source}`;
        const described = [hint && hintId, error && `${id}-error`];
        return (
          <div key={info.source}>
            <label className={styles.checkbox}>
              <input
                type="checkbox"
                className={styles.input}
                checked={value.includes(info.source)}
                onChange={(event) => {
                  toggle(info.source, event.target.checked);
                }}
                aria-invalid={error !== null}
                aria-describedby={
                  described.filter(Boolean).join(" ") || undefined
                }
              />
              <span className={styles.box}>
                <Icon path={check} />
              </span>
              {text.name(info.source)}
            </label>
            {hint && (
              <span id={hintId} className={styles.hint}>
                {hint}
              </span>
            )}
          </div>
        );
      })}
      {error && (
        <span id={`${id}-error`} className={styles.error}>
          {error}
        </span>
      )}
    </fieldset>
  );
}
