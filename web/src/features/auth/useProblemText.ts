import { useTranslations } from "use-intl";
import {
  PASSWORD_MAX_LENGTH,
  PASSWORD_MIN_LENGTH,
  USERNAME_MAX_LENGTH,
  type Problem,
} from "./validation";

/** The message for a problem, in the active language; null for none. */
export function useProblemText() {
  const t = useTranslations("auth.problems");
  return (problem: Problem | null): string | null => {
    switch (problem) {
      case null:
        return null;
      case "usernameTooLong":
        return t(problem, { max: USERNAME_MAX_LENGTH });
      case "passwordTooShort":
        return t(problem, { min: PASSWORD_MIN_LENGTH });
      case "passwordTooLong":
        return t(problem, { max: PASSWORD_MAX_LENGTH });
      default:
        return t(problem);
    }
  };
}
