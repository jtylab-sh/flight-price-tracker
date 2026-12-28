import { useTranslations } from "use-intl";
import { checkName, NAME_MAX_LENGTH } from "./names";

/** The words for a passkey's or key's name that breaks the server's rule; null when it does not. */
export function useNameText() {
  const t = useTranslations("passkeys.problems");
  return (value: string) => {
    const problem = checkName(value);
    return problem && t(problem, { max: NAME_MAX_LENGTH });
  };
}
