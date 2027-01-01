import type { ReactNode } from "react";
import styles from "./index.module.css";

interface Props {
  className?: string;
  /**
   * For words that can change while a list, a calendar or a dialog is open, or
   * as it closes. Never `false`: the attribute counts whatever its value.
   */
  isAlwaysKnown?: true;
  children: ReactNode;
}

/**
 * A line that says what just happened. It is always on the page, empty
 * when there is nothing to say: screen readers announce what changes in a
 * line they already know, not one that appears with its text.
 *
 * An open list, calendar or dialog hides the page, and a line that comes back
 * with new words is new to them too. `isAlwaysKnown` keeps it: React Aria does
 * not hide what has `data-live-announcer`.
 */
export function Status({ className = "", isAlwaysKnown, children }: Props) {
  return (
    <p
      role="status"
      data-live-announcer={isAlwaysKnown}
      className={`${styles.status ?? ""} ${className}`}
    >
      {children}
    </p>
  );
}
