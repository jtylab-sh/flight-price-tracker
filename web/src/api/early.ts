// What `index.html` started before the app's scripts were here. Only in
// memory, and only for the calls that opening the page makes: `watch.ts` says
// when that moment is over.

declare global {
  var early:
    | {
        /** The answers on their way, by address. */
        reads: Map<string, Promise<Response>>;
        /** Ends all of them, also an answer that is still arriving. */
        stop: AbortController;
        /** The other tabs. News of who is signed in drops the reads. */
        tabs: BroadcastChannel;
      }
    | undefined;
}

/**
 * The answer to a read that is on its way already. Each is given out once.
 * `limit` ends it from now on, as it would a call of the app's own.
 */
export function takeEarly({ method, url }: Request, limit: AbortSignal) {
  const { early } = globalThis;
  const answer = method === "GET" ? early?.reads.get(url) : undefined;
  if (!early || !answer) return undefined;
  early.reads.delete(url);
  limit.addEventListener("abort", () => {
    early.stop.abort(limit.reason);
  });
  return answer;
}

/** Drops what nobody took. */
export function dropEarly(): void {
  globalThis.early?.reads.clear();
}
