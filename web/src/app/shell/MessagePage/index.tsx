import { useEffect, type ReactNode } from "react";
import { PageTitle } from "../../../ui/PageTitle";
import { focusMain } from "../Shell";
import styles from "./index.module.css";

interface Props {
  title: string;
  body: string;
  action: ReactNode;
  role?: "alert";
}

/**
 * A page that only says something and offers one way on. It may take the
 * place of the page that had the focus, as when a trip turns out to be gone:
 * it takes the focus when nothing else has it, also when it opens first.
 */
export function MessagePage({ title, body, action, role }: Props) {
  useEffect(() => {
    if (document.activeElement === document.body) focusMain();
  }, []);
  return (
    <div className={styles.page} role={role}>
      <PageTitle>{title}</PageTitle>
      <p>{body}</p>
      {action}
    </div>
  );
}
