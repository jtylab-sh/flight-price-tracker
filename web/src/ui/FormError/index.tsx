import { onlineManager } from "@tanstack/react-query";
import { useSyncExternalStore } from "react";
import { useTranslations } from "use-intl";
import { Icon } from "../Icon";
import { error } from "../icons";
import styles from "./index.module.css";

const watchLine = (onChange: () => void) => onlineManager.subscribe(onChange);

interface Props {
  /** For the field it is about, which names it in `aria-describedby`. */
  id?: string;
  /** Failed some time ago: read in its place, no interruption. */
  isOld?: boolean;
  children: string;
}

/**
 * Why a submitted form or a read failed, and that the device is offline if
 * it is. Screen readers announce it when it appears.
 */
export function FormError({ id, isOld, children }: Props) {
  const t = useTranslations("errors");
  const online = useSyncExternalStore(watchLine, () => navigator.onLine);
  return (
    <p id={id} className={styles.error} role={isOld ? undefined : "alert"}>
      <Icon path={error} />
      {children} {!online && t("offline")}
    </p>
  );
}
