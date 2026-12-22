import { useRef } from "react";
import { Icon } from "../Icon";
import { close } from "../icons";
import styles from "./index.module.css";

export interface Chip {
  id: string;
  label: string;
  /** Accessible name of its remove button, "Remove MXP". */
  removeLabel: string;
}

interface Props {
  /** Accessible name of the list. */
  label: string;
  items: readonly Chip[];
  onRemove: (id: string) => void;
  isDisabled?: boolean;
}

/**
 * Material 3 input chips, each with a native remove button. The focus moves
 * to a neighbour before a chip goes, so it is never lost; after the last
 * one, the caller places it.
 */
export function Chips({ label, items, onRemove, isDisabled = false }: Props) {
  const list = useRef<HTMLUListElement>(null);
  if (items.length === 0) return null;
  const remove = (index: number, id: string) => {
    const buttons = list.current?.querySelectorAll("button");
    (buttons?.[index + 1] ?? buttons?.[index - 1])?.focus();
    onRemove(id);
  };
  return (
    <ul ref={list} className={styles.list} aria-label={label}>
      {items.map((item, index) => (
        <li key={item.id} className={styles.chip}>
          {item.label}
          <button
            type="button"
            className={styles.remove}
            aria-label={item.removeLabel}
            // Not `disabled`: that would drop the focus to the page.
            aria-disabled={isDisabled || undefined}
            onClick={() => {
              if (!isDisabled) remove(index, item.id);
            }}
          >
            <Icon path={close} />
          </button>
        </li>
      ))}
    </ul>
  );
}
