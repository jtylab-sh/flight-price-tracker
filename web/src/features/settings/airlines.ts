import {
  queryOptions,
  useMutation,
  useQueryClient,
} from "@tanstack/react-query";
import { ApiError, api, unwrap, type Schemas } from "../../api";
import { normalize } from "../airports/search";
import { tripKeys } from "../trips/queries";

export type Airline = Schemas["Airline"];

/** The account's blocked airlines. */
export const blockedAirlinesQuery = queryOptions({
  queryKey: ["blocked-airlines"],
  queryFn: () => unwrap(api.GET("/api/me/blocked-airlines")),
  // Long enough that the route loader's read is not repeated on mount.
  staleTime: 30_000,
});

/**
 * Every airline to choose from. It changes only with a new server version,
 * so it is read once, when the search box is first used, and kept.
 */
export const airlinesQuery = queryOptions({
  queryKey: ["airlines"],
  queryFn: () => unwrap(api.GET("/api/airlines")),
  staleTime: Infinity,
  gcTime: Infinity,
});

/**
 * Replaces the blocked airlines. The server then starts every trip's search
 * over, so the trips are read again too.
 */
export function useSaveBlockedAirlines() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (airlines: string[]) =>
      unwrap(api.PUT("/api/me/blocked-airlines", { body: { airlines } })),
    onSuccess: (blocked) => {
      queryClient.setQueryData(blockedAirlinesQuery.queryKey, blocked);
      void queryClient.invalidateQueries({ queryKey: tripKeys.all });
    },
  });
}

/** What a failed save means for the user. */
export const saveFailure = (error: unknown) =>
  error instanceof ApiError &&
  error.problem?.errors?.some(({ code }) => code === "unknown_airline")
    ? "unknown_airline"
    : "saveFailed";

/** An airline as the search offers it, "Ryanair (FR)"; its code without a name. */
export const airlineOption = ({ code, name }: Airline) =>
  name ? `${name} (${code})` : code;

/**
 * The airlines not yet blocked whose name contains the text or whose code
 * starts with it, case and accents aside: an exact code or name first, then
 * names that start with it. Every match is listed, so a name several
 * airlines share ("Norwegian") shows each with its code.
 */
export function matchAirlines(
  airlines: readonly Airline[],
  text: string,
  blocked: readonly string[],
): Airline[] {
  const query = normalize(text.trim());
  if (query === "") return [];
  const rank = ({ code, name }: Airline) => {
    const ownCode = normalize(code);
    const ownName = normalize(name ?? "");
    if (ownCode === query || ownName === query) return 0;
    if (ownName.startsWith(query) || ownCode.startsWith(query)) return 1;
    return ownName.includes(query) ? 2 : null;
  };
  return airlines
    .filter(({ code }) => !blocked.includes(code))
    .map((airline) => ({ airline, rank: rank(airline) }))
    .filter((match) => match.rank !== null)
    .sort((a, b) => (a.rank ?? 0) - (b.rank ?? 0))
    .map(({ airline }) => airline);
}
