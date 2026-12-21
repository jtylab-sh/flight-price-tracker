import { Skeleton } from "../../../ui/Skeleton";
import { PageSkeleton } from "../PageSkeleton";
import styles from "./index.module.css";

/**
 * The first paint, while the session and the first page load: the outline
 * of the app with no content, so nothing shows that might not be allowed.
 */
export function ShellSkeleton() {
  return (
    <div className={styles.shell} aria-busy="true">
      <Skeleton className={styles.top} />
      <Skeleton className={styles.nav} />
      <div className={styles.main}>
        <PageSkeleton />
      </div>
    </div>
  );
}
