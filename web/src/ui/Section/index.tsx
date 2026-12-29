import type { ReactNode } from "react";
import styles from "./index.module.css";

interface Props {
  title: string;
  /** The heading's id, which names the section. */
  titleId: string;
  /** The focus can go to the heading, when what had it is gone. */
  isFocusable?: boolean;
  className?: string;
  children: ReactNode;
}

/** A part of a page such as Settings, under its heading. */
export function Section({
  title,
  titleId,
  isFocusable,
  className = "",
  children,
}: Props) {
  return (
    <section
      className={`${styles.section ?? ""} ${className}`}
      aria-labelledby={titleId}
    >
      <h2 id={titleId} tabIndex={isFocusable ? -1 : undefined}>
        {title}
      </h2>
      {children}
    </section>
  );
}
