import { useId, type ReactNode } from "react";
import { Icon } from "../Icon";
import { check } from "../icons";
import styles from "./index.module.css";
import { toggle } from "./toggle";

export interface CheckboxItem<T extends string> {
  id: T;
  label: ReactNode;
  /** A line under the label. */
  hint?: string | null;
}

interface Props<T extends string> {
  legend: string;
  items: readonly CheckboxItem<T>[];
  value: readonly T[];
  /** The new value, and the box that was pressed. */
  onChange: (value: T[], pressed: T) => void;
  /** A line under the legend, about the whole group. */
  description?: string;
  error?: string | null;
  /** Side by side, wrapping, for short labels. */
  inline?: boolean;
  /**
   * Held while something else finishes: the boxes keep their focus and are
   * announced as unavailable (`aria-disabled`; the native `disabled` would
   * drop the focus), and a click changes nothing.
   */
  isDisabled?: boolean;
}

/**
 * Material 3 checkboxes, one per item. Native checkboxes: the browser's own
 * control costs no script. Values that are not among the items are kept
 * (see `toggle`).
 */
export function Checkboxes<T extends string>({
  legend,
  items,
  value,
  onChange,
  description,
  error = null,
  inline = false,
  isDisabled = false,
}: Props<T>) {
  const id = useId();
  const ids = items.map((item) => item.id);
  return (
    <fieldset
      className={styles.group}
      aria-describedby={description ? `${id}-description` : undefined}
    >
      <legend className={styles.legend}>{legend}</legend>
      {description && (
        <span id={`${id}-description`} className={styles.hint}>
          {description}
        </span>
      )}
      <div className={inline ? styles.inline : styles.items}>
        {items.map((item) => (
          <Checkbox
            key={item.id}
            item={item}
            checked={value.includes(item.id)}
            onChange={(on) => {
              if (!isDisabled)
                onChange(toggle(value, ids, item.id, on), item.id);
            }}
            isDisabled={isDisabled}
            hintId={`${id}-${item.id}`}
            errorId={error ? `${id}-error` : null}
          />
        ))}
      </div>
      {error && (
        <span id={`${id}-error`} className={styles.error}>
          {error}
        </span>
      )}
    </fieldset>
  );
}

function Checkbox<T extends string>({
  item,
  checked,
  onChange,
  hintId,
  errorId,
  isDisabled,
}: {
  item: CheckboxItem<T>;
  checked: boolean;
  onChange: (on: boolean) => void;
  hintId: string;
  /** The group's error, when it has one. */
  errorId: string | null;
  isDisabled: boolean;
}) {
  const described = [item.hint && hintId, errorId];
  return (
    <div>
      <label className={styles.checkbox}>
        <input
          type="checkbox"
          className={styles.input}
          checked={checked}
          onChange={(event) => {
            onChange(event.target.checked);
          }}
          aria-invalid={errorId !== null}
          aria-disabled={isDisabled || undefined}
          aria-describedby={described.filter(Boolean).join(" ") || undefined}
        />
        <span className={styles.box}>
          <Icon path={check} />
        </span>
        {item.label}
      </label>
      {item.hint && (
        <span id={hintId} className={styles.itemHint}>
          {item.hint}
        </span>
      )}
    </div>
  );
}
