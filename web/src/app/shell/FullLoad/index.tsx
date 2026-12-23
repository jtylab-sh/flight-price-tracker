import { useQueryClient } from "@tanstack/react-query";
import { useEffect } from "react";
import { PageSkeleton } from "../PageSkeleton";

/**
 * Stands in for a page whose code is gone: loads its address in full, once
 * nothing is being saved, as that would cancel the save.
 */
export function FullLoad() {
  const queryClient = useQueryClient();
  useEffect(() => {
    const load = () => {
      if (!queryClient.isMutating()) window.location.reload();
    };
    load();
    return queryClient.getMutationCache().subscribe(load);
  }, [queryClient]);
  return <PageSkeleton />;
}
