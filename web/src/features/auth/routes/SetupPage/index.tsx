import { Link } from "react-router";
import { useTranslations } from "use-intl";
import { useLanguage } from "../../../../app/i18n/useLanguage";
import { useSetup } from "../../../../app/session/session";
import { Button } from "../../../../ui/Button";
import { Form } from "../../../../ui/Form";
import { FormError } from "../../../../ui/FormError";
import { TextField } from "../../../../ui/TextField";
import { AuthCard } from "../../components/AuthCard";
import { NewPasswordFields } from "../../components/NewPasswordFields";
import { useProblemText } from "../../useProblemText";
import {
  checkFilled,
  checkUsername,
  formText,
  submitProblem,
} from "../../validation";

/** First run: creates the admin account, in the language on screen. */
export function SetupPage() {
  const t = useTranslations("auth");
  const problemText = useProblemText();
  const { language } = useLanguage();
  const setup = useSetup();
  const problem = setup.isError
    ? submitProblem(setup.error, "wrongSetupCode")
    : null;
  return (
    <AuthCard title={t("setupTitle")} intro={t("setupIntro")}>
      <Form
        onSubmit={(event) => {
          event.preventDefault();
          const form = new FormData(event.currentTarget);
          const setupCode = formText(form, "setupCode");
          const username = formText(form, "username");
          const password = formText(form, "password");
          setup.mutate({ setupCode, username, password, locale: language });
        }}
      >
        <TextField
          name="setupCode"
          label={t("setupCode")}
          description={t("setupCodeHint")}
          autoComplete="one-time-code"
          isRequired
          validate={(value) => problemText(checkFilled(value))}
        />
        <TextField
          name="username"
          label={t("username")}
          autoComplete="username"
          isRequired
          validate={(value) => problemText(checkUsername(value))}
        />
        <NewPasswordFields />
        {problem && <FormError>{problemText(problem) ?? ""}</FormError>}
        {problem === "alreadySetUp" ? (
          <Link to="/sign-in">{t("goToSignIn")}</Link>
        ) : (
          <Button type="submit" isPending={setup.isPending}>
            {t("createAccount")}
          </Button>
        )}
      </Form>
    </AuthCard>
  );
}
