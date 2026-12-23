import { useEffect, useRef, type ReactNode } from "react";
import { useTranslations } from "use-intl";
import { Icon } from "../../../../ui/Icon";
import { flight } from "../../../../ui/icons";
import { PageTitle } from "../../../../ui/PageTitle";
import styles from "./index.module.css";

interface Props {
  title: string;
  intro?: string;
  /** Moves the focus to the title, when the card replaces what had it. */
  focusTitle?: boolean;
  children: ReactNode;
}

/** The page around the sign-in and setup forms: no navigation, one card. */
export function AuthCard({
  title,
  intro,
  focusTitle = false,
  children,
}: Props) {
  const t = useTranslations("app");
  const heading = useRef<HTMLHeadingElement>(null);
  useEffect(() => {
    if (focusTitle) heading.current?.focus();
  }, [focusTitle]);
  return (
    <main className={styles.page}>
      <section className={styles.card} aria-labelledby="auth-title">
        <p className={styles.brand}>
          <Icon path={flight} />
          {t("name")}
        </p>
        <PageTitle
          id="auth-title"
          ref={heading}
          tabIndex={-1}
          className={styles.title}
        >
          {title}
        </PageTitle>
        {intro && <p className={styles.intro}>{intro}</p>}
        {children}
      </section>
    </main>
  );
}
