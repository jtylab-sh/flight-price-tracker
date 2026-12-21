import { Link } from "react-router";
import { useTranslations } from "use-intl";
import { MessagePage } from "../MessagePage";

export function NotFoundPage() {
  const t = useTranslations("errors");
  return (
    <MessagePage
      title={t("notFoundTitle")}
      body={t("notFoundBody")}
      action={<Link to="/trips">{t("backToTrips")}</Link>}
    />
  );
}
