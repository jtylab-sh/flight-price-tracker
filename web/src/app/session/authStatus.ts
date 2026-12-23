import { queryOptions, useQuery } from "@tanstack/react-query";
import { api, unwrap, type Schemas } from "../../api";

export type AuthStatus = Schemas["AuthStatus"] & {
  /** The server no longer takes the session: `user` has to sign in again. */
  ended?: boolean;
  /** `user` is signing out. */
  leaving?: boolean;
};
export type User = Schemas["User"];

// Kept apart from the session actions: the route guards need this on the
// first paint, the actions only load with the pages that use them.

/**
 * Whether the server needs its first account, and who is signed in. The
 * session is this query: it changes only through the actions in `session.ts`
 * and what `watch.ts` finds out. "static" keeps it out of every re-read: the
 * page would forget whose data it holds, and show it to who signs in next.
 */
export const authStatusQuery = queryOptions({
  queryKey: ["auth", "status"],
  queryFn: (): Promise<AuthStatus> => unwrap(api.GET("/api/auth/status")),
  staleTime: "static",
});

/** The signed-in account; null when signed out. */
export function useUser(): User | null {
  return useQuery(authStatusQuery).data?.user ?? null;
}

/** Whether the page waits for its account to sign in again. */
export function useSessionEnded(): boolean {
  return useQuery(authStatusQuery).data?.ended ?? false;
}

/** Whether this server lets people sign in with passkeys. */
export function usePasskeysOn(): boolean {
  return useQuery(authStatusQuery).data?.passkeys ?? false;
}

/** Whether this browser can use passkeys at all. */
export const browserHasPasskeys = () =>
  typeof PublicKeyCredential === "function";
