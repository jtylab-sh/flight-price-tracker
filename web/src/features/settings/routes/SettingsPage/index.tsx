import { useTranslations } from "use-intl";
import { LANGUAGES } from "../../../../app/i18n/language";
import { useLanguage } from "../../../../app/i18n/useLanguage";
import { useUser } from "../../../../app/session/authStatus";
import { useSaveLocale, useSignOut } from "../../../../app/session/session";
import { THEME_PREFERENCES } from "../../../../app/theme/theme";
import { useTheme } from "../../../../app/theme/useTheme";
import { Button } from "../../../../ui/Button";
import { Select } from "../../../../ui/Select";
import { SourcesSection } from "../../../sources/components/SourcesSection";
import { BlockedAirlinesSection } from "../../components/BlockedAirlinesSection";
import { NotificationsSection } from "../../components/NotificationsSection";
import styles from "./index.module.css";

export function SettingsPage() {
  const t = useTranslations();
  const { preference, setPreference } = useTheme();
  const { language, setLanguage } = useLanguage();
  const user = useUser();
  const saveLocale = useSaveLocale();
  const signOut = useSignOut();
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
        onSelect={(next) => {
          setLanguage(next);
          saveLocale.mutate(next);
        }}
      />
      <NotificationsSection />
      <BlockedAirlinesSection />
      <SourcesSection />
      <section className={styles.account} aria-labelledby="account-title">
        <h2 id="account-title">{t("auth.account")}</h2>
        {user && <p>{t("auth.signedInAs", { username: user.username })}</p>}
        <Button
          isPending={signOut.isPending}
          onPress={() => {
            signOut.mutate();
          }}
        >
          {t("auth.signOut")}
        </Button>
      </section>
    </section>
  );
}
