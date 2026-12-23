import { queryOptions } from "@tanstack/react-query";
import { api, ApiError, unwrap } from "../../api";
import { retryRead } from "../../app/queryClient";
import { exploreParams, type ExploreSearch } from "./search";

/**
 * The source is missing, held or not answering, or this account asked it too
 * often: retrying now would not help.
 */
export const isUnavailable = (error: unknown): error is ApiError =>
  error instanceof ApiError && (error.status === 503 || error.status === 429);

/**
 * The cheapest round trip per destination for a search, cached by the
 * search. The server reuses Travelpayouts' answers for an hour, so a
 * search seen in the last minutes is not asked again.
 */
export const exploreQuery = (search: ExploreSearch, currency: string) =>
  queryOptions({
    queryKey: ["explore", search],
    queryFn: () =>
      unwrap(
        api.GET("/api/explore", {
          params: { query: exploreParams(search, currency) },
        }),
      ),
    staleTime: 10 * 60_000,
    retry: (failures, error) =>
      !isUnavailable(error) && retryRead(failures, error),
  });
