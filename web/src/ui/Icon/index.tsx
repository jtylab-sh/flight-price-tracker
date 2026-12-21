import styles from "./index.module.css";

/**
 * A decorative icon; the control around it carries the accessible name.
 * Size it with `--icon-size` on a parent, colour it with `color`.
 */
export function Icon({ path }: { path: string }) {
  return (
    <svg
      className={styles.icon}
      viewBox="0 -960 960 960"
      aria-hidden="true"
      focusable="false"
    >
      <path d={path} />
    </svg>
  );
}
