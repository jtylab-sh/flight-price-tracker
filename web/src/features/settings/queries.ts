import { queryOptions } from "@tanstack/react-query";
import { api, unwrap } from "../../api";

// Kept small and free of components: the router imports it so route loaders
// start these reads while the page's code downloads.

// Long enough that a route loader's read is not repeated on mount.
export const STALE_MS = 30_000;

export const notificationsQuery = queryOptions({
  queryKey: ["notifications"],
  queryFn: () => unwrap(api.GET("/api/me/notifications")),
  staleTime: STALE_MS,
});
