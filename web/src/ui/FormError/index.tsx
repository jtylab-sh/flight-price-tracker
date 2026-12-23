import { useTranslations } from "use-intl";
import { Icon } from "../Icon";
import { error } from "../icons";
import styles from "./index.module.css";

/**
 * Why a submitted form or a read failed, and that the device is offline if
 * it is. Screen readers announce it when it appears.
 */
export function FormError({ children }: { children: string }) {
  const t = useTranslations("errors");
  return (
    <p className={styles.error} role="alert">
      <Icon path={error} />
      {children} {!navigator.onLine && t("offline")}
    </p>
  );
}
