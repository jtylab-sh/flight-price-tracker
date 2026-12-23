import { useQuery } from "@tanstack/react-query";
import { useEffect, useEffectEvent, useState } from "react";
import { useLocation, useNavigate, useNavigation } from "react-router";
import type { Schemas } from "../../api";
import { utcDay } from "../../lib/dates";
import { useNow } from "../../lib/now";
import { tripsQuery } from "../trips/queries";
import {
  addToDraft,
  defaultSearch,
  pending,
  readSearch,
  writeSearch,
  type Draft,
  type ExploreSearch,
} from "./search";

// How long the number fields wait after their last step before searching.
const SETTLE_MS = 700;

/**
 * The search the address holds, filled in from the defaults, and how to
 * change it. Every search is a new history entry, so back and forward
 * step through searches. Number field changes wait until they settle
 * (see `Draft`). Null until the server's limits (and, without airports in
 * the address, the trips) are in.
 */
export function useExploreSearch(server: Schemas["ServerInfo"] | undefined) {
  // Not useSearchParams: its code would join the first load.
  const address = useLocation().search;
  const navigate = useNavigate();
  const today = utcDay(useNow());
  const trips = useQuery(tripsQuery);
  const [draft, setDraft] = useState<Draft>({ address, values: {} });
  const values = pending(draft, address);
  const read =
    server && readSearch(new URLSearchParams(address), today, server);
  // Not `isPending`, which turns true again when trips that failed are read
  // once more: the form would go, and what was typed with it.
  const searched =
    read && (read.values.origins || trips.isFetched)
      ? { ...defaultSearch(trips.data ?? [], today), ...read.values }
      : null;
  const search = searched && { ...searched, ...values };
  const write = async (next: ExploreSearch) => {
    await navigate(
      { search: `?${writeSearch(next).toString()}` },
      { preventScrollReset: true },
    );
  };
  /** Searches the changes still waiting, if any. */
  const flush = async () => {
    if (search && Object.keys(values).length > 0) await write(search);
  };
  const settle = useEffectEvent(() => void flush());
  // On the way to another page nothing is searched: it would lead back here.
  const isStaying = useNavigation().state === "idle";
  useEffect(() => {
    if (!isStaying) return;
    const timer = setTimeout(settle, SETTLE_MS);
    return () => {
      clearTimeout(timer);
    };
  }, [draft, isStaying]);
  if (!read || !searched || !search) return null;
  return {
    /** What the form shows: the address's search with the waiting changes. */
    search,
    /** The address's search, the one that runs. */
    searched,
    today,
    /** Part of the address could not be used. */
    bad: read.bad,
    /** A new search, with any waiting changes. */
    change: (change: Partial<ExploreSearch>) => write({ ...search, ...change }),
    /** A number field's change: searched once the changes settle. */
    adjust: (change: Partial<ExploreSearch>) => {
      setDraft(addToDraft(draft, address, change));
    },
    flush,
  };
}
