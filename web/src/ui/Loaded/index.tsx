import type { UseQueryResult } from "@tanstack/react-query";
import type { ReactNode } from "react";
import { useTranslations } from "use-intl";
import { LoadError } from "../LoadError";
import { Skeleton } from "../Skeleton";

interface Props<T> {
  read: UseQueryResult<T>;
  /** What could not be read, when there is more to say than that. */
  failed?: string;
  /** Style of the skeleton: about the size of the data. */
  skeleton: string | undefined;
  children: (data: T) => ReactNode;
}

/** A read's data, or its skeleton, or its error with a retry. */
export function Loaded<T>({ read, failed, skeleton, children }: Props<T>) {
  const t = useTranslations("errors");
  if (read.data) return children(read.data);
  if (read.isError)
    return (
      <LoadError
        message={failed ?? t("loadError")}
        retryLabel={t("retry")}
        onRetry={() => {
          void read.refetch();
        }}
      />
    );
  return <Skeleton className={skeleton} />;
}
