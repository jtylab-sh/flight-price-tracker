import { useEffect } from "react";
import { PageSkeleton } from "../PageSkeleton";

/** Stands in for a page whose code is gone: loads its address in full. */
export function FullLoad() {
  useEffect(() => {
    window.location.reload();
  }, []);
  return <PageSkeleton />;
}
