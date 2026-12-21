import { useTranslations } from "use-intl";
import { LANGUAGES } from "../../../../app/i18n/language";
import { useLanguage } from "../../../../app/i18n/useLanguage";
import { THEME_PREFERENCES } from "../../../../app/theme/theme";
import { useTheme } from "../../../../app/theme/useTheme";
import { Select } from "../../../../ui/Select";
import styles from "./index.module.css";

export function SettingsPage() {
  const t = useTranslations();
  const { preference, setPreference } = useTheme();
  const { language, setLanguage } = useLanguage();
  return (
    <section className={styles.page} aria-labelledby="settings-title">
      <h1 id="settings-title">{t("settings.title")}</h1>
      <Select
        label={t("theme.label")}
        items={THEME_PREFERENCES.map((id) => ({ id, label: t(`theme.${id}`) }))}
        selected={preference}
        onSelect={setPreference}
      />
      <Select
        label={t("language.label")}
        items={LANGUAGES.map((id) => ({ id, label: t(`language.${id}`) }))}
        selected={language}
        onSelect={setLanguage}
      />
    </section>
  );
}
