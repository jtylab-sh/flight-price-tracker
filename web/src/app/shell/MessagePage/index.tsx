import type { ReactNode } from "react";
import styles from "./index.module.css";

interface Props {
  title: string;
  body: string;
  action: ReactNode;
  role?: "alert";
}

/** A page that only says something and offers one way on. */
export function MessagePage({ title, body, action, role }: Props) {
  return (
    <div className={styles.page} role={role}>
      <h1>{title}</h1>
      <p>{body}</p>
      {action}
    </div>
  );
}
