import styles from "./index.module.css";

/** A placeholder block; the caller's class sets its size to match the content. */
export function Skeleton({ className = "" }: { className?: string }) {
  return (
    <div
      className={`${styles.skeleton ?? ""} ${className}`}
      aria-hidden="true"
    />
  );
}
