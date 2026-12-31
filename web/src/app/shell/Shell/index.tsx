import {
  Activity,
  lazy,
  Suspense,
  useEffect,
  useLayoutEffect,
  useRef,
  type MouseEvent,
} from "react";
import {
  NavigationType,
  Outlet,
  ScrollRestoration,
  useLocation,
  useNavigate,
  useNavigation,
  useNavigationType,
} from "react-router";
import { useTranslations } from "use-intl";
import { loadSignInPage } from "../../routeModules";
import { useSessionEnded } from "../../session/authStatus";
import { noteReplaced } from "../../session/watch";
import { Navigation } from "../Navigation";
import { ShellSkeleton } from "../ShellSkeleton";
import { TopBar } from "../TopBar";
import styles from "./index.module.css";

const SignInPage = lazy(async () => ({
  default: (await loadSignInPage()).SignInPage,
}));

/** Beside sign-in, so drawn only once its code has come. */
function Replaced() {
  useLayoutEffect(noteReplaced, []);
  return null;
}

/** Navigation state that moves the focus to the new page, even on REPLACE. */
export const focusPageState = { focusPage: true };

/**
 * Goes on to `path` once a save is done and there is one. Not when the
 * person left meanwhile, or is on the way to another page: a late answer
 * never takes them away from there.
 */
export function useGoOn(path: string | false | undefined) {
  const navigate = useNavigate();
  const isStaying = useNavigation().state === "idle";
  useEffect(() => {
    if (path && isStaying)
      void navigate(path, { replace: true, state: focusPageState });
  }, [path, isStaying, navigate]);
}

/**
 * Moves the focus to the page when what had it goes away: left alone, it
 * falls back to the top of the document. The page does not scroll for it.
 */
export function focusMain(): void {
  document.getElementById("main")?.focus({ preventScroll: true });
}

/**
 * Without the link's own entry in the history: it would have no key, and
 * `ScrollRestoration` could take it for a place left before.
 */
function skipToContent(event: MouseEvent) {
  event.preventDefault();
  focusMain();
  document.getElementById("main")?.scrollIntoView();
}

function hasFocusRequest(state: unknown): boolean {
  return typeof state === "object" && state !== null && "focusPage" in state;
}

/**
 * The app layout: top bar, navigation and the current page. When the session
 * ends, sign-in takes its place, and the page waits behind it as it was,
 * with what was typed, for the same person to come back.
 */
export function Shell() {
  const t = useTranslations("app");
  const location = useLocation();
  const { pathname } = location;
  const navigationType = useNavigationType();
  const ended = useSessionEnded();
  const shown = ended ? "" : pathname;
  // A reload keeps the state, and is no navigation to follow.
  const asked =
    navigationType !== NavigationType.Pop &&
    hasFocusRequest(location.state as unknown);
  const lastShown = useRef(asked ? null : shown);

  // After a navigation, keyboard and screen reader users land on the new page.
  // Redirects (REPLACE) and the first render keep focus where it is, unless
  // the navigation asks for it (`focusPageState`), as after saving a form or
  // signing in. Coming back from a sign-in in the page's place always moves it.
  useEffect(() => {
    if (lastShown.current === shown) return;
    const isBack = lastShown.current === "";
    lastShown.current = shown;
    if (navigationType !== NavigationType.Replace || asked || isBack)
      focusMain();
  }, [shown, navigationType, asked]);

  return (
    <>
      <Activity mode={ended ? "hidden" : "visible"}>
        <div className={styles.shell}>
          <a className={styles.skipLink} href="#main" onClick={skipToContent}>
            {t("skipToContent")}
          </a>
          <TopBar />
          <Navigation />
          <main id="main" className={styles.main} tabIndex={-1}>
            <Outlet />
          </main>
        </div>
      </Activity>
      {/* A new page starts at its top, back returns to where one was. */}
      <ScrollRestoration />
      {ended && (
        <Suspense fallback={<ShellSkeleton />}>
          <SignInPage ended />
          <Replaced />
        </Suspense>
      )}
    </>
  );
}
