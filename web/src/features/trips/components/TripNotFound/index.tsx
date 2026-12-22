import { Link } from "react-router";
import { useTranslations } from "use-intl";
import { MessagePage } from "../../../../app/shell/MessagePage";

/** A trip address that leads to no trip of this account. */
export function TripNotFound() {
  const t = useTranslations("trip");
  return (
    <MessagePage
      title={t("notFoundTitle")}
      body={t("notFoundBody")}
      action={<Link to="/trips">{t("back")}</Link>}
    />
  );
}
