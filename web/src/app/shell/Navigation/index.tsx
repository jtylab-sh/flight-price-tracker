import { useTranslations } from "use-intl";
import { Icon } from "../../../ui/Icon";
import {
  flight,
  luggage,
  luggageFill,
  settings,
  settingsFill,
  travelExplore,
  travelExploreFill,
} from "../../../ui/icons";
import { NavItem } from "../../../ui/NavItem";
import {
  loadExplorePage,
  loadSettingsPage,
  loadTripsPage,
} from "../../routeModules";
import styles from "./index.module.css";

const DESTINATIONS = [
  {
    key: "trips",
    to: "/trips",
    icon: luggage,
    activeIcon: luggageFill,
    preload: loadTripsPage,
  },
  {
    key: "explore",
    to: "/explore",
    icon: travelExplore,
    activeIcon: travelExploreFill,
    preload: loadExplorePage,
  },
  {
    key: "settings",
    to: "/settings",
    icon: settings,
    activeIcon: settingsFill,
    preload: loadSettingsPage,
  },
] as const;

/** Navigation rail on wide screens, navigation bar on phones. */
export function Navigation() {
  const t = useTranslations("nav");
  return (
    <nav className={styles.nav} aria-label={t("label")}>
      <span className={styles.logo}>
        <Icon path={flight} />
      </span>
      <ul className={styles.list}>
        {DESTINATIONS.map(({ key, ...destination }) => (
          <li key={key}>
            <NavItem {...destination} label={t(key)} />
          </li>
        ))}
      </ul>
    </nav>
  );
}
