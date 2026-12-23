import type { LoaderFunctionArgs } from "react-router";
import { queryClient } from "../../app/queryClient";
import { airportsQuery } from "../airports/useAirports";
import { notificationsQuery } from "../settings/queries";
import { serverInfoQuery, tripQuery, tripsQuery } from "./queries";

// Route loaders: they start a page's reads while its code downloads and
// return at once, so the page paints its skeleton (or cached data) without
// waiting.

/** The trip id of a route, or null when the address holds none. */
export function tripId(param: string | undefined): number | null {
  const id = Number(param);
  return Number.isSafeInteger(id) && id > 0 ? id : null;
}

/** Starts reads without waiting; a failed one shows in its page. */
export function start(...reads: Promise<unknown>[]): void {
  for (const read of reads) read.catch(() => undefined);
}

export function tripsLoader() {
  start(queryClient.query(tripsQuery), queryClient.query(serverInfoQuery));
  return null;
}

// The forms' loaders ask again for what their form starts from, however
// recent the cached answer is, and return when they did (see `useOpened`).

export function newTripLoader() {
  start(
    queryClient.query(serverInfoQuery),
    queryClient.query(airportsQuery),
    queryClient.query({ ...notificationsQuery, staleTime: 0 }),
  );
  return Date.now();
}

export function tripLoader({ params }: LoaderFunctionArgs) {
  const id = tripId(params.id);
  if (id !== null)
    start(queryClient.query(tripQuery(id)), queryClient.query(serverInfoQuery));
  return null;
}

export function editTripLoader({ params }: LoaderFunctionArgs) {
  const id = tripId(params.id);
  if (id !== null)
    start(
      queryClient.query({ ...tripQuery(id), staleTime: 0 }),
      queryClient.query(serverInfoQuery),
      queryClient.query(airportsQuery),
      queryClient.query(notificationsQuery),
    );
  return Date.now();
}
