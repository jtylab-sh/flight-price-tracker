import { useTranslations } from "use-intl";
import { useSignIn } from "../../../../app/session/session";
import { Button } from "../../../../ui/Button";
import { Form } from "../../../../ui/Form";
import { FormError } from "../../../../ui/FormError";
import { TextField } from "../../../../ui/TextField";
import { AuthCard } from "../../components/AuthCard";
import { useProblemText } from "../../useProblemText";
import {
  checkFilled,
  checkPassword,
  formText,
  submitProblem,
} from "../../validation";

export function SignInPage() {
  const t = useTranslations("auth");
  const problemText = useProblemText();
  const signIn = useSignIn();
  return (
    <AuthCard title={t("signInTitle")}>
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
          autoComplete="username"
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
            {problemText(submitProblem(signIn.error, "wrongCredentials")) ?? ""}
          </FormError>
        )}
        <Button type="submit" isPending={signIn.isPending}>
          {t("signIn")}
        </Button>
      </Form>
    </AuthCard>
  );
}
