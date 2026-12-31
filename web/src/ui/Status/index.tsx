import type { ReactNode } from "react";
import styles from "./index.module.css";

interface Props {
  className?: string;
  children: ReactNode;
}

/**
 * A line that says what just happened. It is always on the page, empty
 * when there is nothing to say: screen readers announce what changes in a
 * line they already know, not one that appears with its text. React Aria
 * hides the page behind an open dialog but for `data-live-announcer`: a line
 * that came back with the page as the dialog closes would be new to them.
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
