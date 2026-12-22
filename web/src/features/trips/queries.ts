import {
  queryOptions,
  useQuery,
  useQueryClient,
  type QueryClient,
} from "@tanstack/react-query";
import { api, unwrap } from "../../api";
import {
  detailFromList,
  isNotFound,
  refreshDelay,
  withTrip,
  type TripDetail,
} from "./trips";

// Kept small and free of components: the router imports it so route loaders
// start these reads while the page's code downloads.

/** Every trips query key, so the list and the details change together. */
export const tripKeys = {
  all: ["trips"] as const,
  list: ["trips", "list"] as const,
  detail: (id: number) => ["trips", "detail", id] as const,
};

// Long enough that a loader's read is not repeated when the page mounts.
const STALE_MS = 30_000;

/**
 * What the server allows for trips, and its price sources. The limits change
 * only when the server restarts; the sources' use and holds with each check.
 */
export const serverInfoQuery = queryOptions({
  queryKey: ["server"],
  queryFn: () => unwrap(api.GET("/api/server")),
  staleTime: STALE_MS,
});

export const tripsQuery = queryOptions({
  queryKey: tripKeys.list,
  queryFn: () => unwrap(api.GET("/api/trips")),
  staleTime: STALE_MS,
  refetchInterval: ({ state }) => refreshDelay(state.data ?? [], Date.now()),
});

export const tripQuery = (id: number) =>
  queryOptions({
    queryKey: tripKeys.detail(id),
    queryFn: async ({ client }) => {
      try {
        return await unwrap(
          api.GET("/api/trips/{id}", { params: { path: { id } } }),
        );
      } catch (error) {
        // Deleted elsewhere: the list should not offer it either.
        if (isNotFound(error)) dropFromList(client, id);
        throw error;
      }
    },
    staleTime: STALE_MS,
    refetchInterval: ({ state }) =>
      state.data ? refreshDelay([state.data.trip], Date.now()) : false,
  });

/** One trip; opened from the list, it shows the list's data at once. */
export function useTrip(id: number) {
  const queryClient = useQueryClient();
  return useQuery({
    ...tripQuery(id),
    placeholderData: () => {
      const listed = queryClient
        .getQueryData(tripsQuery.queryKey)
        ?.find((trip) => trip.id === id);
      return listed && detailFromList(listed);
    },
  });
}

/** Puts a trip the server sent into the detail and the list. */
export function storeTrip(queryClient: QueryClient, detail: TripDetail): void {
  queryClient.setQueryData(tripQuery(detail.trip.id).queryKey, detail);
  queryClient.setQueryData(
    tripsQuery.queryKey,
    (list) => list && withTrip(list, detail.trip),
  );
}

/** Takes a deleted trip out of the detail and the list. */
export function forgetTrip(queryClient: QueryClient, id: number): void {
  queryClient.removeQueries({ queryKey: tripKeys.detail(id) });
  dropFromList(queryClient, id);
}

/** Takes a trip out of the list only, leaving its page's query in place. */
export function dropFromList(queryClient: QueryClient, id: number): void {
  queryClient.setQueryData(tripsQuery.queryKey, (list) =>
    list?.filter((trip) => trip.id !== id),
  );
}

/**
 * Stops reads of the trips in flight, so one that started before a change
 * cannot land after it with the old state.
 */
export function stopReads(queryClient: QueryClient): Promise<void> {
  return queryClient.cancelQueries({ queryKey: tripKeys.all });
}
