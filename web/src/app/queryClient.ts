import { QueryClient } from "@tanstack/react-query";
import { ApiError } from "../api";

/** A refusal (4xx) will not change on retry; a failure (network, 5xx) may. */
export function retryRead(failures: number, error: Error): boolean {
  if (error instanceof ApiError && error.status < 500) return false;
  return failures < 3;
}

// One client for the app; query hooks live with their feature.
export const queryClient = new QueryClient({
  defaultOptions: { queries: { retry: retryRead } },
});
