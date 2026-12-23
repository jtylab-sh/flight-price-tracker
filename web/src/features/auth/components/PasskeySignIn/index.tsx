import { useEffect, useState } from "react";
import { useTranslations } from "use-intl";
import { Button } from "../../../../ui/Button";
import { FormError } from "../../../../ui/FormError";
import { Icon } from "../../../../ui/Icon";
import { passkey } from "../../../../ui/icons";
import { Status } from "../../../../ui/Status";
import { keepOffering } from "../../keepOffering";
import { usePasskeySignIn } from "../../usePasskeySignIn";
import { useProblemText } from "../../useProblemText";
import { passkeyProblem, type Problem } from "../../validation";

const canSuggest = () =>
  (
    PublicKeyCredential as Partial<typeof PublicKeyCredential>
  ).isConditionalMediationAvailable?.() ?? Promise.resolve(false);

/**
 * Sign-in with a passkey, no username needed: the button opens the
 * browser's prompt, and where the browser can, its passkeys are also
 * suggested in the username field (conditional mediation) while the page
 * is open and the prompt is not.
 */
export function PasskeySignIn() {
  const t = useTranslations();
  const problemText = useProblemText();
  const { mutate: ask, isPending, data: signedIn } = usePasskeySignIn();
  const { mutateAsync: suggest } = usePasskeySignIn();
  // Kept here, so that a new suggestion does not clear it: the next press does.
  const [problem, setProblem] = useState<Problem | null>(null);
  useEffect(() => {
    // A browser runs one passkey request at a time: a press on the button
    // takes this one back.
    if (isPending || signedIn) return;
    const stop = new AbortController();
    const offer = async (signal: AbortSignal, onAsk: () => void) => {
      try {
        const user = await suggest({ mediation: "conditional", signal, onAsk });
        return user !== null;
      } catch (error) {
        setProblem(passkeyProblem(error));
        return false;
      }
    };
    void canSuggest().then((can) => {
      if (can) void keepOffering(offer, stop.signal);
    });
    return () => {
      stop.abort();
    };
  }, [isPending, signedIn, suggest]);
  return (
    <>
      <Button
        variant="tonal"
        isPending={isPending}
        onPress={() => {
          setProblem(null);
          ask(
            {},
            {
              onError: (error) => {
                setProblem(passkeyProblem(error));
              },
            },
          );
        }}
      >
        <Icon path={passkey} />
        {t("auth.passkeySignIn")}
      </Button>
      <Status>{isPending && t("passkeys.waiting")}</Status>
      {problem && <FormError>{problemText(problem) ?? ""}</FormError>}
    </>
  );
}
