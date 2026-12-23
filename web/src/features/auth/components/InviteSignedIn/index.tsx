import { Link } from "react-router";
import { useTranslations } from "use-intl";
import { useSignOut } from "../../../../app/session/session";
import { Button } from "../../../../ui/Button";
import { INVITE_PATH } from "../../invite";
import { AuthCard } from "../AuthCard";

/** An invite opened by someone signed in: it is for a new account, so they choose. */
export function InviteSignedIn({ username }: { username: string }) {
  const t = useTranslations();
  const signOut = useSignOut(INVITE_PATH);
  return (
    <AuthCard
      title={t("auth.signedInAs", { username })}
      intro={t("auth.inviteSignedIn")}
    >
      <Button
        isPending={signOut.isPending}
        onPress={() => {
          signOut.mutate();
        }}
      >
        {t("auth.signOut")}
      </Button>
      <Link to="/trips" replace>
        {t("errors.backToTrips")}
      </Link>
    </AuthCard>
  );
}
