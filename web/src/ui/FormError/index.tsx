import { Icon } from "../Icon";
import { error } from "../icons";
import styles from "./index.module.css";

/** Why a submitted form failed. Screen readers announce it when it appears. */
export function FormError({ children }: { children: string }) {
  return (
    <p className={styles.error} role="alert">
      <Icon path={error} />
      {children}
    </p>
  );
}
