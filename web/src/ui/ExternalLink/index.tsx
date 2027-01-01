import { useTranslations } from "use-intl";
import { Icon } from "../Icon";
import { openInNew } from "../icons";
import styles from "./index.module.css";

// Keeps the icon on the line of the last word.
const WORD_JOINER = "\u2060";

/** Tells a screen reader that the link this is in opens a new tab. */
export function NewTab() {
  const t = useTranslations("app");
  return <span className={styles.hidden}> {t("newTab")}</span>;
}

/** A text link that leaves the app: it opens a new tab, and says so. */
export function ExternalLink({
  href,
  children,
}: {
  href: string;
  children: string;
}) {
  return (
    <a href={href} target="_blank" rel="noreferrer">
      {children}
      <span className={styles.icon} aria-hidden="true">
        {WORD_JOINER}
        <Icon path={openInNew} />
      </span>
      <NewTab />
    </a>
  );
}
