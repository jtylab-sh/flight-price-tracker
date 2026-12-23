import { onlineManager } from "@tanstack/react-query";
import { useSyncExternalStore } from "react";
import { useTranslations } from "use-intl";
import { Icon } from "../Icon";
import { error } from "../icons";
import styles from "./index.module.css";

const watchLine = (onChange: () => void) => onlineManager.subscribe(onChange);

/**
 * Why a submitted form or a read failed, and that the device is offline if
 * it is. Screen readers announce it when it appears.
 */
export function FormError({ children }: { children: string }) {
  const t = useTranslations("errors");
  const online = useSyncExternalStore(watchLine, () => navigator.onLine);
  return (
    <p className={styles.error} role="alert">
      <Icon path={error} />
      {children} {!online && t("offline")}
    </p>
  );
}
