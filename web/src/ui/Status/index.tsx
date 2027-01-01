import type { ReactNode } from "react";
import styles from "./index.module.css";

interface Props {
  className?: string;
  /** Says what a dialog did, in the moment the dialog closes. */
  isOverDialog?: boolean;
  children: ReactNode;
}

/**
 * A line that says what just happened. It is always on the page, empty
 * when there is nothing to say: screen readers announce what changes in a
 * line they already know, not one that appears with its text.
 * With `isOverDialog` they also know it behind an open dialog: React Aria
 * hides the rest of the page, but not what has `data-live-announcer`.
 */
export function Status({ className = "", isOverDialog, children }: Props) {
  return (
    <p
      role="status"
      data-live-announcer={isOverDialog}
      className={`${styles.status ?? ""} ${className}`}
    >
      {children}
    </p>
  );
}
