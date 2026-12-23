import { useMutation, useQueryClient } from "@tanstack/react-query";
import { useLayoutEffect } from "react";
import { api, unwrap, type Schemas } from "../../api";
import { logger } from "../../lib/logger";
import { changeSession, startOver, tabs } from "./watch";

/** Signs out and goes to sign-in, or to `next`. */
export function useSignOut(next = "/sign-in") {
  const queryClient = useQueryClient();
  const signOut = useMutation({
    mutationFn: () => unwrap(api.POST("/api/auth/logout")),
    onMutate: () => {
      changeSession({ leaving: true });
    },
    onSuccess: () => {
      tabs.postMessage(null);
      startOver(next);
    },
    onError: (error) => {
      logger.warn("sign-out failed", { error });
      // Reads what was not asked for meanwhile.
      changeSession({ leaving: false });
      void queryClient.invalidateQueries();
    },
  });
  const { reset } = signOut;
  // The page is shown again after a new sign-in: that an earlier sign-out
  // failed is no longer true.
  useLayoutEffect(reset, [reset]);
  return signOut;
}

/** Saves the language to the account, so it follows the user to other devices. */
export function useSaveLocale() {
  return useMutation({
    mutationFn: (locale: Schemas["Locale"]) =>
      unwrap(api.PATCH("/api/me", { body: { locale } })),
    onSuccess: (user) => {
      changeSession({ user });
    },
    onError: (error) => {
      logger.warn("language save failed", { error });
    },
  });
}
