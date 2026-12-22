import { useTranslations } from "use-intl";
import type { Schemas } from "../../../../api";
import { failureKey } from "../../../sources/sources";
import { Icon } from "../../../../ui/Icon";
import { error } from "../../../../ui/icons";
import styles from "./index.module.css";

/** Why the last check failed, in plain words. The old prices still stand. */
export function CheckFailure({
  failure,
}: {
  failure: Schemas["CheckFailure"];
}) {
  const t = useTranslations("trip");
  return (
    <div className={styles.failure} role="note">
      <Icon path={error} />
      <div>
        <h2 className={styles.title}>{t("failureTitle")}</h2>
        <p>{t(`failures.${failureKey(failure)}`)}</p>
      </div>
    </div>
  );
}
