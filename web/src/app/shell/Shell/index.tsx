import { useEffect, useRef } from "react";
import {
  NavigationType,
  Outlet,
  useLocation,
  useNavigate,
  useNavigation,
  useNavigationType,
} from "react-router";
import { useTranslations } from "use-intl";
import { Navigation } from "../Navigation";
import { TopBar } from "../TopBar";
import styles from "./index.module.css";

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

function hasFocusRequest(state: unknown): boolean {
  return typeof state === "object" && state !== null && "focusPage" in state;
}

/** The app layout: top bar, navigation and the current page. */
export function Shell() {
  const t = useTranslations("app");
  const main = useRef<HTMLElement>(null);
  const location = useLocation();
  const { pathname } = location;
  const navigationType = useNavigationType();
  const shownPath = useRef(pathname);

  // After a navigation, keyboard and screen reader users land on the new page.
  // Redirects (REPLACE) and the first render keep focus where it is, unless
  // the navigation asks for it (`focusPageState`), as after saving a form.
  const asked = hasFocusRequest(location.state as unknown);
  useEffect(() => {
    if (shownPath.current === pathname) return;
    shownPath.current = pathname;
    if (navigationType !== NavigationType.Replace || asked)
      main.current?.focus();
  }, [pathname, navigationType, asked]);

  return (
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
  );
}
