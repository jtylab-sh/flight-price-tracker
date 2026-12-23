import { useMutation, useQueryClient } from "@tanstack/react-query";
import { api, unwrap, type Schemas } from "../../api";
import { logger } from "../../lib/logger";
import { authStatusQuery } from "./authStatus";
import { startOver, tabs } from "./watch";

/** Signs out and goes to sign-in, or to `next`. */
export function useSignOut(next = "/sign-in") {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: () => unwrap(api.POST("/api/auth/logout")),
    onSuccess: () => {
      tabs.postMessage(null);
      // Until the new page is here, this one asks for nothing more.
      queryClient.setQueryData(
        authStatusQuery.queryKey,
        (status) => status && { ...status, user: null },
      );
      startOver(next);
    },
    onError: (error) => {
      logger.warn("sign-out failed", { error });
    },
  });
}

/** Saves the language to the account, so it follows the user to other devices. */
export function useSaveLocale() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (locale: Schemas["Locale"]) =>
      unwrap(api.PATCH("/api/me", { body: { locale } })),
    onSuccess: (user) => {
      queryClient.setQueryData(
        authStatusQuery.queryKey,
        (status) => status && { ...status, user },
      );
    },
    onError: (error) => {
      logger.warn("language save failed", { error });
    },
  });
}
