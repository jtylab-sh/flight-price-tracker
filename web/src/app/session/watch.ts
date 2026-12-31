import { api, unwrap } from "../../api";
import { queryClient } from "../queryClient";
import { authStatusQuery, type AuthStatus, type User } from "./authStatus";

// The session belongs to the browser, not to a tab: it can end, or become
// another account's, while a page is open. Here a page finds out.

const STATUS = "/api/auth/status";

/** What the page knows of its session: nothing before the first answer. */
export const session = () => queryClient.getQueryData(authStatusQuery.queryKey);

/** Changes what the page knows of its session. */
export function changeSession(change: Partial<AuthStatus>): void {
  queryClient.setQueryData(
    authStatusQuery.queryKey,
    (status) => status && { ...status, ...change },
  );
}

/** Whether sign-in is drawn in the place of a page whose session ended. */
export let isReplaced = false;

/** Notes that it is, until what this returns is called. */
export function noteReplaced() {
  isReplaced = true;
  return () => {
    isReplaced = false;
  };
}

/** Asks the sign-in page to say what another tab did. */
export const ELSEWHERE = "?elsewhere";

/** The other tabs, told who is signed in now, or that nobody is. */
export const tabs = new BroadcastChannel("session");

/**
 * Opens `address` as a new page, so nothing of the account that was here
 * goes along: no answer it read, no save still running, nothing typed.
 */
export function startOver(address: string, state: object | null = null): void {
  document.body.hidden = true;
  window.history.replaceState(state, "", address);
  window.location.reload();
}

const [opening] = performance.getEntriesByType(
  "navigation",
) as PerformanceNavigationTiming[];

let isStartedLink = false;

/**
 * Whether the page's address is a link that was opened. Not after Back or a
 * reload: signing out reloads, and either may bring up the address of the
 * person before. A link that started over while it loaded still is one.
 */
export const isLink = () => opening?.type === "navigate" || isStartedLink;

/**
 * Takes the note that the page is a link that started over out of the
 * history: Back may bring the next person to the same entry. It counts only
 * for the reload it was made for, which may have been left before it got here.
 */
export function noteStartedLink(): void {
  const state = history.state as { isLink?: boolean } | null;
  if (!state?.isLink) return;
  isStartedLink = opening?.type === "reload";
  history.replaceState({ ...state, isLink: false }, "");
}

// Whose data a page may show. Its first reads leave in the same moment as the
// question of who is signed in, so with the same cookie: they are answered for
// the person that the answer names, or it names nobody. Therefore:
// - any later read waits for that answer, and when the question has to be
//   asked again, what was read before is dropped (`watchSession`);
// - until the answer a page is nobody's: any news starts it over, and what it
//   asks then leaves after the change the news tells of;
// - an answer that names someone makes it theirs, until it starts over: news
//   of anyone else, or of nobody, starts it over;
// - on a page of nobody, whoever signs in finds nothing that was read before;
// - a change without news (an expired session) shows as a refusal, because
//   every call names the account of the page;
// - a page the browser kept while it was left missed the news: it stays
//   covered until the server has said whose session it is (`kept.ts`).

/** Drops all that was read, but who is signed in. */
function dropReads(): void {
  queryClient.removeQueries({
    predicate: ({ queryKey }) => queryKey[0] !== authStatusQuery.queryKey[0],
  });
}

/** Remembers who signed in; the page they had open goes on where it was. */
export function setSignedIn(user: User): void {
  const back = session()?.user;
  changeSession({ setupRequired: false, user, ended: false });
  if (back) void queryClient.invalidateQueries();
  else dropReads();
}

/** What another tab's news means for this one; `goOn` once someone is in. */
function hear(user: User | null, goOn: () => void): void {
  const status = session();
  const mine = status?.user;
  if (!status)
    // The key, as `router.tsx` gives one to a page opened by its address.
    startOver(
      window.location.href,
      isLink() ? { key: String(Date.now()), isLink: true } : null,
    );
  else if (mine && mine.id !== user?.id) startOver(`/sign-in${ELSEWHERE}`);
  else if (user) {
    setSignedIn(user);
    if (!mine) goOn();
  }
}

/** Asks the server whether the session is still that of the page's person. */
export async function isStillOurs(): Promise<boolean> {
  const { user } = await unwrap(api.GET(STATUS));
  return user?.id === session()?.user?.id;
}

// Here a 401 means a wrong password, setup code, invite or passkey, not an
// ended session.
const SIGN_IN_PATHS = [
  "/api/auth/login",
  "/api/auth/setup",
  "/api/auth/accept-invite",
  "/api/auth/passkey",
];

/** Whether an answer says the session is gone (expired, or ended elsewhere). */
export function endsSession(status: number, schemaPath: string): boolean {
  return status === 401 && !SIGN_IN_PATHS.includes(schemaPath);
}

/**
 * Keeps the page true to the browser's session. Another tab says when
 * someone signs in or out. Every call names the account the page shows, and
 * the server refuses it when that is not who is signed in. A refused page
 * asks to sign in again (`Shell`), and keeps what was typed for the same
 * person only.
 */
export function watchSession(goOn: () => void): void {
  noteStartedLink();
  tabs.onmessage = ({ data }: MessageEvent<User | null>) => {
    hear(data, goOn);
  };
  // Over once the calls that opening the page makes have left.
  let isFirstMoment = true;
  setTimeout(() => {
    isFirstMoment = false;
  });
  api.use({
    async onRequest({ request, schemaPath }) {
      if (!session() && !isFirstMoment) {
        if (schemaPath === STATUS) dropReads();
        else if (!SIGN_IN_PATHS.includes(schemaPath))
          await queryClient.query(authStatusQuery);
      }
      const user = session()?.user;
      if (user) request.headers.set("x-account-id", String(user.id));
    },
    onResponse({ response, schemaPath }) {
      if (endsSession(response.status, schemaPath))
        changeSession({ ended: true });
    },
  });
}
