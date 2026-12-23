/**
 * The server forgets a sign-in it started after 5 minutes (`LIFETIME` in
 * server/src/auth/passkeys/ceremonies.rs), while a browser keeps suggesting
 * the passkey for as long as the page is open: renewed before that.
 */
const RENEW_MS = 4 * 60_000;
/** An offer over sooner than this was refused by the browser, not by a person. */
const REFUSED_MS = 1000;
/** Long enough that a browser that always refuses hardly asks the server. */
const RETRY_MS = 30_000;

/**
 * Keeps one offer open until it succeeds (answers true) or `stop` aborts:
 * an old one is taken back and made again, and so is one that failed: at
 * once after a person tried it, later when the browser did not open it.
 */
export async function keepOffering(
  offer: (signal: AbortSignal) => Promise<boolean>,
  stop: AbortSignal,
): Promise<void> {
  while (!stop.aborted) {
    const start = Date.now();
    const old = new AbortController();
    const renew = setTimeout(() => {
      old.abort();
    }, RENEW_MS);
    const done = await offer(AbortSignal.any([stop, old.signal]));
    clearTimeout(renew);
    if (done) return;
    if (Date.now() - start < REFUSED_MS)
      await new Promise((resolve) => setTimeout(resolve, RETRY_MS));
  }
}
