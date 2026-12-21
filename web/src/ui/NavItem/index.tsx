import { NavLink } from "react-router";
import { logger } from "../../lib/logger";
import { Icon } from "../Icon";
import styles from "./index.module.css";

interface Props {
  to: string;
  label: string;
  icon: string;
  activeIcon: string;
  /** Loads the route's code when the user shows intent, so the click is instant. */
  preload: () => Promise<unknown>;
}

/** A navigation rail or bar destination. */
export function NavItem({ to, label, icon, activeIcon, preload }: Props) {
  const onIntent = () => {
    preload().catch((error: unknown) => {
      logger.warn("route preload failed", { to, error });
    });
  };

  return (
    <NavLink
      to={to}
      className={styles.item}
      onPointerEnter={onIntent}
      onFocus={onIntent}
      onTouchStart={onIntent}
    >
      {({ isActive }) => (
        <>
          <span className={styles.indicator}>
            <Icon path={isActive ? activeIcon : icon} />
          </span>
          <span className={styles.label}>{label}</span>
        </>
      )}
    </NavLink>
  );
}
