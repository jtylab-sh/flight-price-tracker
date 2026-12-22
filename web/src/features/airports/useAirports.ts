import { queryOptions, useQuery } from "@tanstack/react-query";

/**
 * The airport list, loaded on first use and kept for the whole session. The
 * code that builds it loads with it, so route loaders can start it cheaply.
 */
export const airportsQuery = queryOptions({
  queryKey: ["airports"],
  queryFn: async () => (await import("./airports")).loadAirportData(),
  staleTime: Infinity,
  gcTime: Infinity,
});

export function useAirports() {
  return useQuery(airportsQuery);
}
