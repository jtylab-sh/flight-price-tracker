import { useLayoutEffect } from "react";
import { createPortal } from "react-dom";
import { useTranslations } from "use-intl";
import { Button } from "../../../ui/Button";
import { APP } from "../../../ui/PageTitle/title";
import { useSessionEnded } from "../authStatus";
import { ask, cover, uncover, useIsStuck } from "../kept";
import styles from "./index.module.css";

cover.className = styles.screen ?? "";

/** What covers a page that the browser kept (`kept.ts`) says to its person. */
export function KeptPage() {
  const t = useTranslations("errors");
  const isStuck = useIsStuck();
  const ended = useSessionEnded();

  // Together with sign-in, which takes the page's place (`Shell`).
  useLayoutEffect(() => {
    if (ended) uncover(APP);
  }, [ended]);

  return createPortal(
    <div className={styles.message}>
      {/* Not `Status`: the cover hides the place that speaks for it too. */}
      <p role="status">{isStuck && t("unreachable")}</p>
      {isStuck && <Button onPress={() => void ask()}>{t("retry")}</Button>}
    </div>,
    cover,
  );
}
