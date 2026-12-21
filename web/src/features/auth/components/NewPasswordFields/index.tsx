import { useState } from "react";
import { useTranslations } from "use-intl";
import { TextField } from "../../../../ui/TextField";
import { useProblemText } from "../../useProblemText";
import {
  checkNewPassword,
  checkRepeat,
  PASSWORD_MIN_LENGTH,
} from "../../validation";

/** A new password, typed twice. The form gets it as `password`. */
export function NewPasswordFields() {
  const t = useTranslations("auth");
  const problemText = useProblemText();
  // The repeat field is checked against what is typed here.
  const [password, setPassword] = useState("");
  return (
    <>
      <TextField
        name="password"
        type="password"
        label={t("password")}
        description={t("passwordHint", { min: PASSWORD_MIN_LENGTH })}
        autoComplete="new-password"
        isRequired
        value={password}
        onChange={setPassword}
        validate={(value) => problemText(checkNewPassword(value))}
      />
      <TextField
        type="password"
        label={t("repeatPassword")}
        autoComplete="new-password"
        isRequired
        validate={(value) => problemText(checkRepeat(value, password))}
      />
    </>
  );
}
