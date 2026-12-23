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

/** Whether this server lets people sign in with passkeys. */
export function usePasskeysOn(): boolean {
  return useQuery(authStatusQuery).data?.passkeys ?? false;
}

/** Whether this browser can use passkeys at all. */
export const browserHasPasskeys = () =>
  typeof PublicKeyCredential === "function";

/** Drops every cached answer but the status: nothing of an account outlives its session. */
export function forgetAccountData(queryClient: QueryClient): void {
  queryClient.removeQueries({
    predicate: ({ queryKey }) => queryKey[0] !== authStatusQuery.queryKey[0],
  });
}

/**
 * Ends the session in the app: nobody is signed in, `go` leaves the page,
 * and only then are the account's answers dropped. Dropped any earlier, the
 * page still on screen would lose what it shows.
 */
export async function leaveAccount(
  queryClient: QueryClient,
  go: () => Promise<void> | void,
): Promise<void> {
  queryClient.setQueryData(
    authStatusQuery.queryKey,
    (status) => status && { ...status, user: null },
  );
  await go();
  forgetAccountData(queryClient);
}
