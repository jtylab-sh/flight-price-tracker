import { useSyncExternalStore, type ReactNode } from "react";
import styles from "./index.module.css";

// The width where the globe moves beside the content: as in the CSS module.
const WIDE = "(min-width: 900px)";

const subscribe = (change: () => void) => {
  const query = matchMedia(WIDE);
  query.addEventListener("change", change);
  return () => {
    query.removeEventListener("change", change);
  };
};
const isWide = () => matchMedia(WIDE).matches;

interface Props {
  /** The id of the page's title, in `header`. */
  labelledBy: string;
  header: ReactNode;
  globe: ReactNode;
  children: ReactNode;
}

/**
 * A page with a globe: above the content on a phone, beside it on a wide
 * screen, kept in view. The keyboard follows the screen: on a phone the
 * globe comes first, on a wide screen the content does, so nobody tabs
 * through the canvas and its credits to reach the page. Keyed, so the
 * globe moves without being drawn again.
 */
export function GlobeLayout({ labelledBy, header, globe, children }: Props) {
  const wide = useSyncExternalStore(subscribe, isWide);
  const parts = [
    <div key="globe" className={styles.globe}>
      {globe}
    </div>,
    <div key="content" className={styles.content}>
      {children}
    </div>,
  ];
  return (
    <section className={styles.page} aria-labelledby={labelledBy}>
      <header className={styles.header}>{header}</header>
      {wide ? parts.toReversed() : parts}
    </section>
  );
}
