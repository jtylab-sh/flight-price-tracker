import {
  queryOptions,
  useQuery,
  type QueryClient,
} from "@tanstack/react-query";
import { api, unwrap, type Schemas } from "../../api";

export type AuthStatus = Schemas["AuthStatus"];
export type User = Schemas["User"];

// Kept apart from the session actions: the route guards need this on the
// first paint, the actions only load with the pages that use them.

/**
 * Whether the server needs its first account, and who is signed in. The
 * session is this query: it changes only through the actions in `session.ts`.
 */
export const authStatusQuery = queryOptions({
  queryKey: ["auth", "status"],
  queryFn: () => unwrap(api.GET("/api/auth/status")),
  staleTime: Infinity,
});

/** The signed-in account; null only while signing out. */
export function useUser(): User | null {
  return useQuery(authStatusQuery).data?.user ?? null;
}

/** Drops every cached answer but the status: nothing of an account outlives its session. */
export function forgetAccountData(queryClient: QueryClient): void {
  queryClient.removeQueries({
    predicate: ({ queryKey }) => queryKey[0] !== authStatusQuery.queryKey[0],
  });
}
