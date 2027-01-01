// What `index.html` started before the app's scripts were here. Only in
// memory, and only for the calls that opening the page makes: `watch.ts` says
// when that moment is over.

declare global {
  var early:
    | {
        /** The answers on their way, by address. */
        reads: Record<string, Promise<Response>>;
        /** The other tabs. News of who is signed in drops the reads. */
        tabs: BroadcastChannel;
      }
    | undefined;
}

/** The answer to a read that is on its way already. Each is given out once. */
export function takeEarly({ method, url }: Request) {
  const reads = globalThis.early?.reads;
  const answer = method === "GET" ? reads?.[url] : undefined;
  if (answer) delete reads?.[url];
  return answer;
}

/** Drops what nobody took. */
export function dropEarly(): void {
  if (globalThis.early) globalThis.early.reads = {};
}
