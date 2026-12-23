import { lazy, type ComponentType } from "react";
import { useTranslations } from "use-intl";
import { LANGUAGES } from "../../../../app/i18n/language";
import { useLanguage } from "../../../../app/i18n/useLanguage";
import { useUser } from "../../../../app/session/authStatus";
import { useSaveLocale, useSignOut } from "../../../../app/session/session";
import { THEME_PREFERENCES } from "../../../../app/theme/theme";
import { useTheme } from "../../../../app/theme/useTheme";
import { Button } from "../../../../ui/Button";
import { ButtonLink } from "../../../../ui/ButtonLink";
import { Checkboxes } from "../../../../ui/Checkboxes";
import { FormError } from "../../../../ui/FormError";
import { Icon } from "../../../../ui/Icon";
import { group } from "../../../../ui/icons";
import { PageTitle } from "../../../../ui/PageTitle";
import { Select } from "../../../../ui/Select";
import { BlockedAirlinesSection } from "../../components/BlockedAirlinesSection";
import { LazySection } from "../../components/LazySection";
import { NotificationsSection } from "../../components/NotificationsSection";
import { settingsSections, type Section } from "../../sections";
import styles from "./index.module.css";

// Loaded after the page, behind a skeleton of about their size: the
// passkeys' code (WebAuthn included), the API keys, and the price sources,
// which only the admin sees.
const PasskeysSection = lazy(async () => ({
  default: (await import("../../components/PasskeysSection")).PasskeysSection,
}));
const ApiKeysSection = lazy(async () => ({
  default: (await import("../../components/ApiKeysSection")).ApiKeysSection,
}));
const SourcesSection = lazy(async () => ({
  default: (await import("../../../sources/components/SourcesSection"))
    .SourcesSection,
}));

function Passkeys() {
  const t = useTranslations("passkeys");
  return (
    <LazySection title={t("title")} skeleton={styles.passkeysSkeleton}>
      <PasskeysSection />
    </LazySection>
  );
}

function ApiKeys() {
  const t = useTranslations("apiKeys");
  return (
    <LazySection title={t("title")} skeleton={styles.apiKeysSkeleton}>
      <ApiKeysSection Checkboxes={Checkboxes} />
    </LazySection>
  );
}

function Sources() {
  const t = useTranslations("sources");
  return (
    <LazySection title={t("title")} skeleton={styles.sourcesSkeleton}>
      <SourcesSection />
    </LazySection>
  );
}

/** The admin's way to the people screen. */
function People() {
  const t = useTranslations("people");
  return (
    <section className={styles.account} aria-labelledby="people-link-title">
      <h2 id="people-link-title">{t("title")}</h2>
      <p>{t("settingsIntro")}</p>
      <ButtonLink to="/settings/people" variant="tonal">
        <Icon path={group} />
        {t("manage")}
      </ButtonLink>
    </section>
  );
}

function Account() {
  const t = useTranslations("auth");
  const user = useUser();
  const signOut = useSignOut();
  return (
    <section className={styles.account} aria-labelledby="account-title">
      <h2 id="account-title">{t("account")}</h2>
      {user && <p>{t("signedInAs", { username: user.username })}</p>}
      <Button
        isPending={signOut.isPending}
        onPress={() => {
          signOut.mutate();
        }}
      >
        {t("signOut")}
      </Button>
      {signOut.isError && <FormError>{t("signOutFailed")}</FormError>}
    </section>
  );
}

const SECTIONS: Record<Section, ComponentType> = {
  notifications: NotificationsSection,
  airlines: BlockedAirlinesSection,
  passkeys: Passkeys,
  apiKeys: ApiKeys,
  sources: Sources,
  people: People,
  account: Account,
};

export function SettingsPage() {
  const t = useTranslations();
  const { preference, setPreference } = useTheme();
  const { language, setLanguage } = useLanguage();
  const user = useUser();
  const saveLocale = useSaveLocale();
  return (
    <section className={styles.page} aria-labelledby="settings-title">
      <PageTitle id="settings-title">{t("settings.title")}</PageTitle>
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
      {saveLocale.isError && <FormError>{t("trip.failed.update")}</FormError>}
      {settingsSections(user?.isAdmin ?? false).map((section) => {
        const Part = SECTIONS[section];
        return <Part key={section} />;
      })}
    </section>
  );
}
