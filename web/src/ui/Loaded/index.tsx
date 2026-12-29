import type { UseQueryResult } from "@tanstack/react-query";
import type { ReactNode } from "react";
import { LoadError } from "../LoadError";
import { Skeleton } from "../Skeleton";

interface Props<T> {
  read: UseQueryResult<T>;
  /** As `LoadError` says it. */
  failed?: string;
  /** Style of the skeleton: about the size of the data. */
  skeleton: string | undefined;
  children: (data: T) => ReactNode;
}

/** A read's data, or its skeleton, or its error with a retry. */
export function Loaded<T>({ read, failed, skeleton, children }: Props<T>) {
  if (read.data) return children(read.data);
  if (read.isError)
    return (
      <LoadError
        message={failed}
        onRetry={() => {
          void read.refetch();
        }}
      />
    );
  return <Skeleton className={skeleton} />;
}
