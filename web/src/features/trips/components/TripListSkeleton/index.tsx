import { Skeleton } from "../../../../ui/Skeleton";
import styles from "./index.module.css";

/** The outline of the trips list while it loads: three cards. */
export function TripListSkeleton() {
  return (
    <div className={styles.list}>
      {[0, 1, 2].map((key) => (
        <div key={key} className={styles.card}>
          <Skeleton className={styles.title} />
          <Skeleton className={styles.price} />
          <Skeleton className={styles.line} />
          <Skeleton className={styles.short} />
        </div>
      ))}
    </div>
  );
}
