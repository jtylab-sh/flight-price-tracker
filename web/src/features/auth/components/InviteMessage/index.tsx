import { Link } from "react-router";
import { useTranslations } from "use-intl";
import { AuthCard } from "../AuthCard";

/**
 * Why there is no form. `noToken`: the page holds no invite, as after a
 * reload, and the link may still work. `refused`: the server answers a
 * wrong, used, expired or revoked invite alike, so the page cannot say which.
 */
export function InviteMessage({ reason }: { reason: "noToken" | "refused" }) {
  const t = useTranslations("auth");
  const refused = reason === "refused";
  return (
    <AuthCard
      title={t(refused ? "inviteNotWorking" : "inviteReopen")}
      intro={t(refused ? "inviteNotWorkingBody" : "inviteReopenBody")}
      // It takes the place of the form that was sent, and of its focus.
      focusTitle={refused}
    >
      <Link to="/sign-in" replace>
        {t("goToSignIn")}
      </Link>
    </AuthCard>
  );
}
