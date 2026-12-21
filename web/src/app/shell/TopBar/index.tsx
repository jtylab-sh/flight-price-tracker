import { useTranslations } from "use-intl";
import { IconButton } from "../../../ui/IconButton";
import { darkMode, lightMode } from "../../../ui/icons";
import { useTheme } from "../../theme/useTheme";
import styles from "./index.module.css";

/** App name plus a light/dark toggle; the full choice lives in Settings. */
export function TopBar() {
  const t = useTranslations();
  const { theme, setPreference } = useTheme();
  const next = theme === "dark" ? "light" : "dark";
  return (
    <header className={styles.bar}>
      <span className={styles.title}>{t("app.name")}</span>
      <IconButton
        icon={next === "light" ? lightMode : darkMode}
        label={t(
          next === "light" ? "theme.switchToLight" : "theme.switchToDark",
        )}
        onPress={() => {
          setPreference(next);
        }}
      />
    </header>
  );
}
