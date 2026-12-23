import { useMutation } from "@tanstack/react-query";
import { api, unwrap } from "../../api";
import { useEnterApp } from "../../app/session/session";
import { logger } from "../../lib/logger";

interface Request {
  mediation?: CredentialMediationRequirement;
  signal?: AbortSignal;
  /** Called as the browser is asked, once the server has answered. */
  onAsk?: () => void;
}

/**
 * Signs in with a passkey the browser offers; the WebAuthn code downloads
 * when it starts. A cancelled one ends as null, and so does a
 * suggestion in the username field that fails before a passkey is picked.
 */
export function usePasskeySignIn() {
  const enterApp = useEnterApp();
  return useMutation({
    mutationFn: async ({ mediation, signal, onAsk }: Request) => {
      const asked = async () => {
        const [{ getPasskey }, challenge] = await Promise.all([
          import("../../lib/webauthn"),
          unwrap(api.POST("/api/auth/passkey/challenge")),
        ]);
        onAsk?.();
        const credential = await getPasskey(
          challenge.options,
          mediation,
          signal,
        );
        return credential && { challenge, credential };
      };
      // A suggestion nobody asked for fails quietly: the button still works.
      const picked = await asked().catch((error: unknown) => {
        if (mediation !== "conditional") throw error;
        logger.warn("passkey suggestion failed", { error });
        return null;
      });
      if (!picked) return null;
      const { challenge, credential } = picked;
      return unwrap(
        api.POST("/api/auth/passkey", {
          body: {
            ceremonyId: challenge.ceremonyId,
            credential: credential as Record<string, never>,
          },
        }),
      );
    },
    onSuccess: (user) => {
      if (user) enterApp(user);
    },
  });
}
