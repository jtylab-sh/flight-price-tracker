import type { ReactNode } from "react";
import { Icon } from "../../../../ui/Icon";
import styles from "./index.module.css";

interface Props {
  icon: string;
  title: string;
  /** The text, and an action when there is one. */
  children: ReactNode;
}

/** Where the destinations would be: why there are none, and what to do. */
export function ExploreMessage({ icon, title, children }: Props) {
  return (
    <div className={styles.message}>
      <Icon path={icon} />
      <h2 className={styles.title}>{title}</h2>
      {children}
    </div>
  );
}
