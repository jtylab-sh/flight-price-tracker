import { useTranslations } from "use-intl";
import { ButtonLink } from "../../../../ui/ButtonLink";
import { Icon } from "../../../../ui/Icon";
import { luggage } from "../../../../ui/icons";
import styles from "./index.module.css";

/** The trips list before the first trip. */
export function EmptyTrips() {
  const t = useTranslations("trips");
  return (
    <div className={styles.empty}>
      <Icon path={luggage} />
      <h2 className={styles.title}>{t("emptyTitle")}</h2>
      <p>{t("emptyBody")}</p>
      <ButtonLink to="/trips/new">{t("add")}</ButtonLink>
    </div>
  );
}
