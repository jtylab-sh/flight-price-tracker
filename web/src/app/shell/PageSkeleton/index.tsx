import { Skeleton } from "../../../ui/Skeleton";
import styles from "./index.module.css";

/** Holds a page's place while its code downloads on the first visit. */
export function PageSkeleton() {
  return (
    <div className={styles.page}>
      <Skeleton className={styles.title} />
      <Skeleton className={styles.block} />
    </div>
  );
}
