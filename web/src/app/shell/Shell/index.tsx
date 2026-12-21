import { useEffect, useRef } from "react";
import {
  NavigationType,
  Outlet,
  useLocation,
  useNavigationType,
} from "react-router";
import { useTranslations } from "use-intl";
import { Navigation } from "../Navigation";
import { TopBar } from "../TopBar";
import styles from "./index.module.css";

/** The app layout: top bar, navigation and the current page. */
export function Shell() {
  const t = useTranslations("app");
  const main = useRef<HTMLElement>(null);
  const { pathname } = useLocation();
  const navigationType = useNavigationType();
  const shownPath = useRef(pathname);

  // After a navigation, keyboard and screen reader users land on the new page.
  // Redirects (REPLACE) and the first render keep focus where it is.
  useEffect(() => {
    if (shownPath.current === pathname) return;
    shownPath.current = pathname;
    if (navigationType !== NavigationType.Replace) main.current?.focus();
  }, [pathname, navigationType]);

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
