import { useTranslations } from "use-intl";
import { Icon } from "../../../../ui/Icon";
import { cloudOff } from "../../../../ui/icons";
import styles from "./index.module.css";

/** Shown while the server has no price source: trips save but are not checked. */
export function NoSourceNotice() {
  const t = useTranslations("trips");
  return (
    <div className={styles.notice} role="note">
      <Icon path={cloudOff} />
      <div>
        <h2 className={styles.title}>{t("noSourceTitle")}</h2>
        <p>{t("noSourceBody")}</p>
      </div>
    </div>
  );
}
