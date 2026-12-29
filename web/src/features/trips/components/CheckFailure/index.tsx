import { useTranslations } from "use-intl";
import type { Schemas } from "../../../../api";
import { error } from "../../../../ui/icons";
import { Notice } from "../../../../ui/Notice";
import { failureKey } from "../../../sources/sources";

/** Why the last check failed, in plain words. The old prices still stand. */
export function CheckFailure({
  failure,
}: {
  failure: Schemas["CheckFailure"];
}) {
  const t = useTranslations("trip");
  return (
    <Notice
      tone="error"
      icon={error}
      title={t("failureTitle")}
      body={t(`failures.${failureKey(failure)}`)}
    />
  );
}
