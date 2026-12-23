import { useTranslations } from "use-intl";
import { checkPasskeyName, PASSKEY_NAME_MAX_LENGTH } from "./passkeys";

/** The words for a passkey name that breaks the server's rule; null when it does not. */
export function usePasskeyNameText() {
  const t = useTranslations("passkeys.problems");
  return (value: string) => {
    const problem = checkPasskeyName(value);
    return problem && t(problem, { max: PASSKEY_NAME_MAX_LENGTH });
  };
}
