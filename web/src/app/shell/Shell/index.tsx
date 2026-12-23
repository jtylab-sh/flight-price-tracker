import { Activity, lazy, Suspense, useEffect, useRef } from "react";
import {
  NavigationType,
  Outlet,
  useLocation,
  useNavigationType,
} from "react-router";
import { useTranslations } from "use-intl";
import { loadSignInPage } from "../../routeModules";
import { useSessionEnded } from "../../session/authStatus";
import { Navigation } from "../Navigation";
import { ShellSkeleton } from "../ShellSkeleton";
import { TopBar } from "../TopBar";
import styles from "./index.module.css";

const SignInPage = lazy(async () => ({
  default: (await loadSignInPage()).SignInPage,
}));

/** Navigation state that moves the focus to the new page, even on REPLACE. */
export const focusPageState = { focusPage: true };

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
  const main = useRef<HTMLElement>(null);
  const location = useLocation();
  const { pathname } = location;
  const navigationType = useNavigationType();
  const ended = useSessionEnded();
  const shown = ended ? "" : pathname;
  const lastShown = useRef(shown);

  // After a navigation, keyboard and screen reader users land on the new page.
  // Redirects (REPLACE) and the first render keep focus where it is, unless
  // the navigation asks for it (`focusPageState`), as after saving a form.
  // Coming back from a sign-in in the page's place always moves it.
  const asked = hasFocusRequest(location.state as unknown);
  useEffect(() => {
    if (lastShown.current === shown) return;
    const isBack = lastShown.current === "";
    lastShown.current = shown;
    if (navigationType !== NavigationType.Replace || asked || isBack)
      main.current?.focus();
  }, [shown, navigationType, asked]);

  return (
    <>
      <Activity mode={ended ? "hidden" : "visible"}>
        <div className={styles.shell}>
          <a className={styles.skipLink} href="#main">
            {t("skipToContent")}
          </a>
          <TopBar />
          <Navigation />
          <main id="main" ref={main} className={styles.main} tabIndex={-1}>
            <Outlet />
          </main>
        </div>
      </Activity>
      {ended && (
        <Suspense fallback={<ShellSkeleton />}>
          <SignInPage ended />
        </Suspense>
      )}
    </>
  );
}
