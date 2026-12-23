import { QueryClient } from "@tanstack/react-query";
import { ApiError } from "../api";
import { authStatusQuery } from "./session/authStatus";

/** A refusal (4xx) will not change on retry; a failure (network, 5xx) may. */
export function retryRead(failures: number, error: Error): boolean {
  if (error instanceof ApiError && error.status < 500) return false;
  // Waited for long enough already.
  if (error.name === "TimeoutError") return false;
  return failures < 3;
}

// One client for the app; query hooks live with their feature.
export const queryClient: QueryClient = new QueryClient({
  defaultOptions: {
    // Offline, calls fail at once instead of waiting: a save given up must
    // not happen later. What is on screen is read again once online.
    mutations: { networkMode: "always" },
    queries: {
      networkMode: "always",
      refetchOnReconnect: true,
      retry: retryRead,
      // Signed out or on the way out, a page asks for nothing: it stays on
      // screen for a moment, and its parts may still be arriving.
      enabled: () => {
        const status = queryClient.getQueryData(authStatusQuery.queryKey);
        return status?.user !== null && !status?.leaving;
      },
    },
  },
});
