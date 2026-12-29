import { Icon } from "../Icon";
import styles from "./index.module.css";

interface Props {
  tone: "info" | "error";
  icon: string;
  title: string;
  body: string;
}

/** Something the page has to say before the rest, in a box of its own. */
export function Notice({ tone, icon, title, body }: Props) {
  const error = tone === "error" ? (styles.error ?? "") : "";
  return (
    <div className={`${styles.notice ?? ""} ${error}`} role="note">
      <Icon path={icon} />
      <div>
        <h2 className={styles.title}>{title}</h2>
        <p>{body}</p>
      </div>
    </div>
  );
}
