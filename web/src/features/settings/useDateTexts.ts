import { useTranslations } from "use-intl";
import { useFormat } from "../../app/i18n/useFormat";

interface Dates {
  createdAt: string;
  lastUsedAt?: string | null;
}

/** When a passkey or key was added and last used, in words. */
export function useDateTexts({ createdAt, lastUsedAt }: Dates) {
  const t = useTranslations("passkeys");
  const format = useFormat();
  const date = (at: string) => ({ date: format.date(new Date(at)) });
  return [
    t("addedOn", date(createdAt)),
    lastUsedAt ? t("lastUsed", date(lastUsedAt)) : t("neverUsed"),
  ];
}
