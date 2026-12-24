import { api, unwrap } from "../../api";
import { queryClient } from "../queryClient";
import { authStatusQuery, type AuthStatus, type User } from "./authStatus";

// The session belongs to the browser, not to a tab: it can end, or become
// another account's, while a page is open. Here a page finds out.

const session = () => queryClient.getQueryData(authStatusQuery.queryKey);

/** Changes what the page knows of its session. */
export function changeSession(change: Partial<AuthStatus>): void {
  queryClient.setQueryData(
    authStatusQuery.queryKey,
    (status) => status && { ...status, ...change },
  );
}

/** Asks the sign-in page to say what another tab did. */
export const ELSEWHERE = "?elsewhere";

/** The other tabs, told who is signed in now, or that nobody is. */
export const tabs = new BroadcastChannel("session");

/**
 * Opens `address` as a new page, so nothing of the account that was here
 * goes along: no answer it read, no save still running, nothing typed.
 */
export function startOver(address: string): void {
  document.body.hidden = true;
  window.history.replaceState(null, "", address);
  window.location.reload();
}

// Whose data a page may show. Its first reads leave together with the question
// of who is signed in, so each may be answered for another session. Therefore:
// - until the first answer a page is nobody's: any news starts it over, and
//   what it asks then leaves after the change the news tells of;
// - an answer that names someone makes it theirs, until it starts over: news
//   of anyone else, or of nobody, starts it over;
// - on a page of nobody, whoever signs in finds nothing that was read before;
// - a change without news (an expired session) shows as a refusal, because
//   every call names the account of the page (`watchSession`).

/** Remembers who signed in; the page they had open goes on where it was. */
export function setSignedIn(user: User): void {
  const back = session()?.user;
  changeSession({ setupRequired: false, user, ended: false });
  if (back) void queryClient.invalidateQueries();
  else
    queryClient.removeQueries({
      predicate: ({ queryKey }) => queryKey[0] !== authStatusQuery.queryKey[0],
    });
}

/** What another tab's news means for this one, which `go` can move. */
function hear(user: User | null, go: (to: string) => void): void {
  const status = session();
  const mine = status?.user;
  if (!status || (mine && mine.id !== user?.id))
    startOver(`/sign-in${ELSEWHERE}`);
  else if (user) {
    setSignedIn(user);
    if (!mine) go(ELSEWHERE);
  }
}

/**
 * Back to a page the browser kept whole: it missed what happened meanwhile.
 * It was hidden when it was left, and shows again once the server has said
 * whose session it is, or cannot be asked: then it is like any page left
 * open. Unseen but not `hidden`, so that focus and scroll stay.
 */
async function comeBack(): Promise<void> {
  const status = session();
  if (!status) {
    window.location.reload();
    return;
  }
  const mine = status.user;
  try {
    const { user } = await unwrap(api.GET("/api/auth/status"));
    if (mine && mine.id !== user?.id) changeSession({ ended: true });
  } catch {
    // Offline, say. The reads below are tried again, and refused later.
  }
  void queryClient.invalidateQueries();
  // After what the change draws.
  setTimeout(() => {
    show(true);
  });
}

function show(isShown: boolean): void {
  document.documentElement.style.opacity = isShown ? "" : "0";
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
export function watchSession(go: (to: string) => void): void {
  tabs.onmessage = ({ data }: MessageEvent<User | null>) => {
    hear(data, go);
  };
  window.addEventListener("pagehide", ({ persisted }) => {
    if (persisted) show(false);
  });
  window.addEventListener("pageshow", ({ persisted }) => {
    if (persisted) void comeBack();
  });
  api.use({
    onRequest({ request }) {
      const user = session()?.user;
      if (user) request.headers.set("x-account-id", String(user.id));
    },
    onResponse({ response, schemaPath }) {
      if (endsSession(response.status, schemaPath))
        changeSession({ ended: true });
    },
  });
}
