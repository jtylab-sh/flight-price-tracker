import { api } from "../../api";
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

/** Remembers who signed in; the page they had open goes on where it was. */
export function setSignedIn(user: User): void {
  const back = session()?.user;
  changeSession({ setupRequired: false, user, ended: false });
  if (back) void queryClient.invalidateQueries();
}

/** What another tab's news means for this one, which `go` can move. */
function hear(user: User | null, go: (to: string) => void): void {
  const status = session();
  // Still loading: what it has read by now may be the last person's, so the
  // news waits for the answer of who is signed in, and counts then.
  if (!status) {
    queryClient.query(authStatusQuery).then(
      () => {
        hear(user, go);
      },
      () => undefined,
    );
    return;
  }
  const mine = status.user;
  if (mine && mine.id !== user?.id) startOver(`/sign-in${ELSEWHERE}`);
  else if (user) {
    setSignedIn(user);
    if (!mine) go(ELSEWHERE);
  }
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
  // Back to a page the browser kept whole: it missed what happened meanwhile.
  // Its reads are refused when the session is not its own any more.
  window.addEventListener("pageshow", ({ persisted }) => {
    if (persisted) void queryClient.invalidateQueries();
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
