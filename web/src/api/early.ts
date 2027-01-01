// What `index.html` started before the app's scripts were here. Only in
// memory, and only for the calls that opening the page makes: `watch.ts` says
// when that moment is over.

interface EarlyRead {
  answer: Promise<Response>;
  /** Ends it, also while its answer is arriving. */
  stop: AbortController;
}

declare global {
  var early:
    | {
        /** What nobody took yet, by address. */
        reads: Map<string, EarlyRead>;
        /** The other tabs. News of who is signed in drops the reads. */
        tabs: BroadcastChannel;
        /** Ends and forgets what nobody took. */
        drop: () => void;
      }
    | undefined;
}

/**
 * The answer to a read that is on its way already. Each is given out once.
 * `limit` ends it from now on, as it would a call of the app's own.
 */
export function takeEarly({ method, url }: Request, limit: AbortSignal) {
  const { early } = globalThis;
  const read = method === "GET" ? early?.reads.get(url) : undefined;
  if (!read) return undefined;
  early?.reads.delete(url);
  limit.addEventListener("abort", () => {
    read.stop.abort(limit.reason);
  });
  return read.answer;
}
