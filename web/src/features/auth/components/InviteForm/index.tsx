import { useTranslations } from "use-intl";
import { ApiError } from "../../../../api";
import { useLanguage } from "../../../../app/i18n/useLanguage";
import { useAcceptInvite } from "../../../../app/session/session";
import { Button } from "../../../../ui/Button";
import { Form } from "../../../../ui/Form";
import { FormError } from "../../../../ui/FormError";
import { TextField } from "../../../../ui/TextField";
import { forgetInviteToken } from "../../invite";
import { useProblemText } from "../../useProblemText";
import {
  checkUsername,
  formText,
  submitProblem,
  usernameRefusal,
} from "../../validation";
import { AuthCard } from "../AuthCard";
import { InviteMessage } from "../InviteMessage";
import { NewPasswordFields } from "../NewPasswordFields";

/** A new account from an invite, in the language on screen. */
export function InviteForm({ token }: { token: string }) {
  const t = useTranslations("auth");
  const problemText = useProblemText();
  const { language } = useLanguage();
  const accept = useAcceptInvite();
  const error = accept.error;
  if (error instanceof ApiError && error.status === 401)
    return <InviteMessage reason="refused" />;
  const usernameProblem = usernameRefusal(error);
  const formProblem =
    error && !usernameProblem ? submitProblem(error, "generic") : null;
  return (
    <AuthCard title={t("inviteTitle")} intro={t("inviteIntro")}>
      <Form
        validationErrors={
          usernameProblem
            ? { username: problemText(usernameProblem) ?? "" }
            : {}
        }
        onSubmit={(event) => {
          event.preventDefault();
          const form = new FormData(event.currentTarget);
          accept.mutate(
            {
              token,
              username: formText(form, "username"),
              password: formText(form, "password"),
              locale: language,
            },
            { onSuccess: forgetInviteToken },
          );
        }}
      >
        <TextField
          name="username"
          label={t("username")}
          autoComplete="username"
          isRequired
          validate={(value) => problemText(checkUsername(value))}
        />
        <NewPasswordFields />
        {formProblem && <FormError>{problemText(formProblem) ?? ""}</FormError>}
        <Button type="submit" isPending={accept.isPending}>
          {t("createAccount")}
        </Button>
      </Form>
    </AuthCard>
  );
}
