import { useQuery } from "@tanstack/react-query";
import { loadAirportData } from "./airports";

/** The airport list, loaded on first use and kept for the whole session. */
export function useAirports() {
  return useQuery({
    queryKey: ["airports"],
    queryFn: loadAirportData,
    staleTime: Infinity,
    gcTime: Infinity,
  });
}
