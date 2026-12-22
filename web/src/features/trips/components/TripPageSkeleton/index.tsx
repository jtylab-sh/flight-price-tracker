import { Skeleton } from "../../../../ui/Skeleton";
import styles from "./index.module.css";

/** The outline of a trip page while it loads. */
export function TripPageSkeleton() {
  return (
    <div className={styles.page}>
      <Skeleton className={styles.title} />
      <Skeleton className={styles.facts} />
      <div className={styles.columns}>
        <Skeleton className={styles.best} />
        <Skeleton className={styles.chart} />
      </div>
      <Skeleton className={styles.options} />
    </div>
  );
}
