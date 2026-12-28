import { queryOptions } from "@tanstack/react-query";
import { api, STALE_MS, unwrap } from "../../api";

// Kept small and free of components: the router imports it so route loaders
// start these reads while the page's code downloads.

export const notificationsQuery = queryOptions({
  queryKey: ["notifications"],
  queryFn: () => unwrap(api.GET("/api/me/notifications")),
  staleTime: STALE_MS,
});
