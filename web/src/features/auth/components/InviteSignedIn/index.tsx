import { Link } from "react-router";
import { useTranslations } from "use-intl";
import { useSignOut } from "../../../../app/session/session";
import { Button } from "../../../../ui/Button";
import { FormError } from "../../../../ui/FormError";
import { INVITE_PATH } from "../../invite";
import { AuthCard } from "../AuthCard";

interface Props {
  username: string;
  token: string;
}

/** An invite opened by someone signed in: it is for a new account, so they choose. */
export function InviteSignedIn({ username, token }: Props) {
  const t = useTranslations();
  // Signing out opens a new page: as the link did, it hands over the token.
  const signOut = useSignOut(`${INVITE_PATH}#${token}`);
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
      {signOut.isError && <FormError>{t("auth.signOutFailed")}</FormError>}
      <Link to="/trips" replace>
        {t("errors.backToTrips")}
      </Link>
    </AuthCard>
  );
}
