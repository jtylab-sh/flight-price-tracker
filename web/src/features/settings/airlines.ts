import {
  queryOptions,
  useMutation,
  useQueryClient,
} from "@tanstack/react-query";
import { ApiError, api, unwrap, type Schemas } from "../../api";
import { dayToDate } from "../../lib/dates";
import { normalize } from "../airports/search";
import { tripKeys } from "../trips/queries";
import { STALE_MS } from "./queries";

export type Airline = Schemas["Airline"];
export type SafetyList = Schemas["SafetyList"];

interface ListChange<T> {
  add?: T[];
  remove?: T[];
}

/** Only what was pressed: the rest may have changed elsewhere meanwhile. */
interface Changes {
  airlines?: ListChange<string>;
  safetyLists?: ListChange<SafetyList["id"]>;
}

/**
 * The account's blocked airlines. Not in `queries.ts`: without this file
 * the first load drops the airport search and TanStack's mutation code
 * too, and the trip form, which needs both, goes over its own budget.
 */
export const blockedAirlinesQuery = queryOptions({
  queryKey: ["blocked-airlines"],
  queryFn: () => unwrap(api.GET("/api/me/blocked-airlines")),
  staleTime: STALE_MS,
});

/**
 * Every airline to choose from. It changes only with a new server version,
 * so it is read once, when the search box is first used, and kept.
 */
export const airlinesQuery = queryOptions({
  queryKey: ["airlines"],
  queryFn: () => unwrap(api.GET("/api/airlines", { cache: "default" })),
  staleTime: Infinity,
  gcTime: Infinity,
});

/**
 * Changes the blocked airlines, the safety lists turned on, or both. Saves
 * run one after another, so quick changes end in the last one. The server
 * may then start every trip's search over, so the trips are read again too.
 */
export function useSaveBlockedAirlines() {
  const queryClient = useQueryClient();
  return useMutation({
    scope: { id: "blocked-airlines" },
    mutationFn: (changes: Changes) =>
      unwrap(api.PUT("/api/me/blocked-airlines", { body: changes })),
    onSuccess: async (blocked) => {
      const { queryKey } = blockedAirlinesQuery;
      // A read that started before the save would bring the old lists back.
      await queryClient.cancelQueries({ queryKey });
      queryClient.setQueryData(queryKey, blocked);
      void queryClient.invalidateQueries({ queryKey: tripKeys.all });
    },
  });
}

/** The lists as shown: turned on as a save under way asks, if one does. */
export const shownLists = (
  lists: readonly SafetyList[],
  saving: Changes | undefined,
): SafetyList[] => {
  const { add = [], remove = [] } = saving?.safetyLists ?? {};
  return lists.map((list) => ({
    ...list,
    on: add.includes(list.id) || (list.on && !remove.includes(list.id)),
  }));
};

/** The texts a list's hint is made of, in order. */
export type ListHint =
  | { key: "listCount"; count: number; date: Date }
  | { key: "listChecked" | "listFailing"; date: Date };

/**
 * What to say under a list: how many airlines it covers and its date, then
 * for the admin, who runs the server's refresh, when the server last read
 * it and since when it could not, if it could not.
 */
export function listHint(
  { airlines, date, checkedAt, failingSince }: SafetyList,
  isAdmin: boolean,
): ListHint[] {
  const hint: ListHint[] = [
    { key: "listCount", count: airlines, date: dayToDate(date) },
  ];
  if (!isAdmin) return hint;
  if (checkedAt) hint.push({ key: "listChecked", date: new Date(checkedAt) });
  if (failingSince)
    hint.push({ key: "listFailing", date: new Date(failingSince) });
  return hint;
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
