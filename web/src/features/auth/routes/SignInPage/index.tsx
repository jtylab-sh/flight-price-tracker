import { useLayoutEffect } from "react";
import { Link, useLocation } from "react-router";
import { useTranslations } from "use-intl";
import {
  browserHasPasskeys,
  usePasskeysOn,
  useUser,
} from "../../../../app/session/authStatus";
import { useSignIn } from "../../../../app/session/enter";
import { signInDrawn } from "../../../../app/session/kept";
import { ELSEWHERE } from "../../../../app/session/watch";
import { Button } from "../../../../ui/Button";
import { Form } from "../../../../ui/Form";
import { FormError } from "../../../../ui/FormError";
import { TextField } from "../../../../ui/TextField";
import { AuthCard } from "../../components/AuthCard";
import { PasskeySignIn } from "../../components/PasskeySignIn";
import { useProblemText } from "../../useProblemText";
import {
  checkFilled,
  checkPassword,
  formText,
  signInProblem,
} from "../../validation";

/**
 * Sign-in, also in place of a page whose session ended (`ended`). With
 * `ELSEWHERE` it first says what another tab did: signed out, or signed
 * someone in, whose account this tab opens only when asked.
 */
export function SignInPage({ ended = false }) {
  const t = useTranslations("auth");
  const tErrors = useTranslations("errors");
  const elsewhere = useLocation().search === ELSEWHERE && !ended;
  const user = useUser();
  const problemText = useProblemText();
  const signIn = useSignIn();
  const passkeys = usePasskeysOn() && browserHasPasskeys();
  useLayoutEffect(() => {
    if (ended) signInDrawn();
  }, [ended]);
  if (elsewhere && user)
    return (
      <AuthCard title={t("signedInAs", { username: user.username })} focusTitle>
        {/* A new page, in the language of that account. */}
        <Link to="/trips" replace reloadDocument>
          {tErrors("backToTrips")}
        </Link>
      </AuthCard>
    );
  const news = ended ? "sessionEnded" : elsewhere ? "signedOutElsewhere" : null;
  return (
    <AuthCard
      title={t("signInTitle")}
      intro={news ? t(news) : undefined}
      focusTitle={news !== null}
    >
      <Form
        onSubmit={(event) => {
          event.preventDefault();
          const form = new FormData(event.currentTarget);
          signIn.mutate({
            username: formText(form, "username"),
            password: formText(form, "password"),
          });
        }}
      >
        <TextField
          name="username"
          label={t("username")}
          autoComplete="username webauthn"
          isRequired
          validate={(value) => problemText(checkFilled(value))}
        />
        <TextField
          name="password"
          type="password"
          label={t("password")}
          autoComplete="current-password"
          isRequired
          validate={(value) => problemText(checkPassword(value))}
        />
        {signIn.isError && (
          <FormError>
            {problemText(signInProblem(signIn.error)) ?? ""}
          </FormError>
        )}
        <Button type="submit" isPending={signIn.isPending}>
          {t("signIn")}
        </Button>
      </Form>
      {passkeys && <PasskeySignIn />}
    </AuthCard>
  );
}
