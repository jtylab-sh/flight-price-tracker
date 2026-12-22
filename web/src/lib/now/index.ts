import { useSyncExternalStore } from "react";

/** How often the shared clock ticks: relative times are in minutes. */
export const TICK_MS = 30_000;

let now = Date.now();
let timer: ReturnType<typeof setInterval> | undefined;
const listeners = new Set<() => void>();

/** Starts the one shared clock with its first listener, stops it with the last. */
export function subscribe(listener: () => void): () => void {
  listeners.add(listener);
  if (listeners.size === 1) {
    now = Date.now();
    timer = setInterval(() => {
      now = Date.now();
      for (const each of listeners) each();
    }, TICK_MS);
  }
  return () => {
    listeners.delete(listener);
    if (listeners.size === 0) clearInterval(timer);
  };
}

/** The clock's time; read before anyone listens, it is caught up first. */
export function getNow(): number {
  // Within a second it stays the same, as React wants of a snapshot.
  if (listeners.size === 0 && Date.now() - now >= 1000) now = Date.now();
  return now;
}

/**
 * The time from one shared clock, ticking every half minute, so "checked 2
 * minutes ago" and whether a check is due stay true while the page is open.
 * Components pass it down to whatever formats a relative time.
 */
export function useNow(): number {
  return useSyncExternalStore(subscribe, getNow);
}
