import { queryOptions } from "@tanstack/react-query";
import { api, unwrap } from "../../api";

// Kept small and free of components: the router imports it so the route
// loader starts these reads while the page's code downloads.

export const usersQuery = queryOptions({
  queryKey: ["users"],
  queryFn: () => unwrap(api.GET("/api/users")),
});

export const invitesQuery = queryOptions({
  queryKey: ["invites"],
  queryFn: () => unwrap(api.GET("/api/invites")),
});
