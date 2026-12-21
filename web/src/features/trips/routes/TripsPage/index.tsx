import { useTranslations } from "use-intl";
import { Icon } from "../../../../ui/Icon";
import { luggage } from "../../../../ui/icons";
import styles from "./index.module.css";

export function TripsPage() {
  const t = useTranslations("trips");
  return (
    <section className={styles.page} aria-labelledby="trips-title">
      <h1 id="trips-title">{t("title")}</h1>
      <div className={styles.empty}>
        <Icon path={luggage} />
        <h2 className={styles.emptyTitle}>{t("emptyTitle")}</h2>
        <p>{t("emptyBody")}</p>
      </div>
    </section>
  );
}
