/**
 * The server forgets a sign-in it started after 5 minutes (`LIFETIME` in
 * server/src/auth/passkeys/ceremonies.rs), while a browser keeps suggesting
 * the passkey for as long as the page is open: renewed before that.
 */
const RENEW_MS = 4 * 60_000;
/** A browser that ends an offer sooner than this refused it, not a person. */
const REFUSED_MS = 1000;
/** Long enough that offers nobody ever sees hardly ask the server. */
const RETRY_MS = 30_000;

/**
 * Keeps one offer open until it succeeds (answers true) or `stop` aborts:
 * an old one is taken back and made again, and so is one that failed: at
 * once after a person tried it, later when the browser did not open it or
 * was never asked. `offer` calls `asked` as it asks the browser.
 */
export async function keepOffering(
  offer: (signal: AbortSignal, asked: () => void) => Promise<boolean>,
  stop: AbortSignal,
): Promise<void> {
  while (!stop.aborted) {
    let askedAt = Infinity;
    const old = new AbortController();
    const renew = setTimeout(() => {
      old.abort();
    }, RENEW_MS);
    const done = await offer(AbortSignal.any([stop, old.signal]), () => {
      askedAt = Date.now();
    });
    clearTimeout(renew);
    if (done) return;
    if (Date.now() - askedAt < REFUSED_MS)
      await new Promise((resolve) => setTimeout(resolve, RETRY_MS));
  }
}
