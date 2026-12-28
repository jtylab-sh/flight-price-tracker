import { useEffect, useRef, type ReactNode, type RefObject } from "react";
import styles from "./index.module.css";
import { rowAfter } from "./rowAfter";

interface RowsProps<T> {
  /** Accessible name of the list. */
  label: string;
  /** Id of the heading above, which takes the focus after the last row goes. */
  headingId: string;
  items: readonly T[];
  /** Id of the thing the person removed last, if any. */
  removed: number | null;
  /** Takes the focus after a removal, for rows whose only button removes. */
  focusAfter?: RefObject<HTMLElement | null>;
  /** What to say when there is nothing; left out of a list that never is. */
  empty?: string;
  children: (item: T) => ReactNode;
}

/**
 * A list of things, each a Row. When the person removes one, its button goes
 * with the focus: that moves to `focusAfter`, or else to the row that took
 * its place or the heading, never back to the top of the page.
 */
export function Rows<T extends { id: number }>({
  label,
  headingId,
  items,
  removed,
  focusAfter,
  empty,
  children,
}: RowsProps<T>) {
  const list = useRef<HTMLUListElement>(null);
  const before = useRef(items);
  useEffect(() => {
    const at = rowAfter(before.current, items, removed);
    before.current = items;
    // Someone who went on to something else meanwhile stays there.
    if (at === null || document.activeElement !== document.body) return;
    const next =
      focusAfter?.current ??
      list.current?.children[at]?.querySelector("button") ??
      document.getElementById(headingId);
    next?.focus();
  }, [items, removed, focusAfter, headingId]);
  if (items.length === 0) return <p className={styles.empty}>{empty}</p>;
  return (
    <ul ref={list} className={styles.rows} aria-label={label}>
      {items.map((item) => children(item))}
    </ul>
  );
}

interface RowProps {
  title: ReactNode;
  /** Lines under the title, in a quieter color. */
  details: string[];
  /** Buttons for this thing, at the end of the row (below it on phones). */
  actions?: ReactNode;
}

export function Row({ title, details, actions }: RowProps) {
  return (
    <li className={styles.row}>
      <div className={styles.text}>
        <span className={styles.title}>{title}</span>
        {details.map((detail) => (
          <span key={detail} className={styles.detail}>
            {detail}
          </span>
        ))}
      </div>
      {actions && <div className={styles.actions}>{actions}</div>}
    </li>
  );
}
