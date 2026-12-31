import { useTranslations } from "use-intl";
import { cloudOff } from "../../../../ui/icons";
import { Notice } from "../../../../ui/Notice";

/** Shown while the server has no price source: trips save but are not checked. */
export function NoSourceNotice() {
  const t = useTranslations("trips");
  return (
    <Notice
      tone="info"
      icon={cloudOff}
      title={t("noSourceTitle")}
      body={t("noSourceBody")}
    />
  );
}
