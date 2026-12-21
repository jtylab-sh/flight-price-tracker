import type { ReactNode } from "react";
import { useTranslations } from "use-intl";
import { Icon } from "../../../../ui/Icon";
import { flight } from "../../../../ui/icons";
import styles from "./index.module.css";

interface Props {
  title: string;
  intro?: string;
  children: ReactNode;
}

/** The page around the sign-in and setup forms: no navigation, one card. */
export function AuthCard({ title, intro, children }: Props) {
  const t = useTranslations("app");
  return (
    <main className={styles.page}>
      <section className={styles.card} aria-labelledby="auth-title">
        <p className={styles.brand}>
          <Icon path={flight} />
          {t("name")}
        </p>
        <h1 id="auth-title">{title}</h1>
        {intro && <p className={styles.intro}>{intro}</p>}
        {children}
      </section>
    </main>
  );
}
