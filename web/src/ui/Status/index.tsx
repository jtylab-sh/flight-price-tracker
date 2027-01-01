import type { ReactNode } from "react";
import styles from "./index.module.css";

interface Props {
  className?: string;
  children: ReactNode;
}

/**
 * A line that says what just happened. It is always on the page, empty
 * when there is nothing to say: screen readers announce what changes in a
 * line they already know, not one that appears with its text.
 *
 * An open list, calendar or dialog hides the page, and a line that comes back
 * with new words would be new to them too, so every line has the mark that
 * React Aria does not hide. The cost: behind what is open they still find the
 * line, and the parts of the page it is in, without the rest of their text.
 */
export function Status({ className = "", children }: Props) {
  return (
    <p
      role="status"
      data-live-announcer="true"
      className={`${styles.status ?? ""} ${className}`}
    >
      {children}
    </p>
  );
}
