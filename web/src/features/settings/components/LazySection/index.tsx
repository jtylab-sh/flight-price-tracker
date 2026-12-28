import { Suspense, type ReactNode } from "react";
import { useTranslations } from "use-intl";
import { Boundary } from "../../../../ui/Boundary";
import { LoadError } from "../../../../ui/LoadError";
import { Skeleton } from "../../../../ui/Skeleton";
import styles from "./index.module.css";

interface Props {
  title: string;
  /** Style of the skeleton: about the section's size. */
  skeleton: string | undefined;
  children: ReactNode;
}

/** A section of Settings whose code loads after the page, behind a skeleton. */
export function LazySection({ title, skeleton, children }: Props) {
  const t = useTranslations("errors");
  return (
    <Boundary
      what="section"
      fallback={
        <section className={styles.failed}>
          <h2>{title}</h2>
          <LoadError
            message={t("loadError")}
            retryLabel={t("reload")}
            // Browsers can keep a failed download: only a reload surely asks again.
            onRetry={() => {
              window.location.reload();
            }}
          />
        </section>
      }
    >
      <Suspense fallback={<Skeleton className={skeleton} />}>
        {children}
      </Suspense>
    </Boundary>
  );
}
