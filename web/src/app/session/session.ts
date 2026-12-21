import { useMutation, useQueryClient } from "@tanstack/react-query";
import { useNavigate } from "react-router";
import { ApiError, api, unwrap, type Schemas } from "../../api";
import { logger } from "../../lib/logger";
import { useLanguage } from "../i18n/useLanguage";
import {
  authStatusQuery,
  forgetAccountData,
  type AuthStatus,
  type User,
} from "./authStatus";

/** Remembers the account, takes its language and opens the app. */
function useEnterApp() {
  const queryClient = useQueryClient();
  const navigate = useNavigate();
  const { setLanguage } = useLanguage();
  return (user: User) => {
    forgetAccountData(queryClient);
    const status: AuthStatus = { setupRequired: false, user };
    queryClient.setQueryData(authStatusQuery.queryKey, status);
    setLanguage(user.locale);
    void navigate("/trips", { replace: true });
  };
}

export function useSignIn() {
  const enterApp = useEnterApp();
  return useMutation({
    mutationFn: (body: Schemas["Credentials"]) =>
      unwrap(api.POST("/api/auth/login", { body })),
    onSuccess: enterApp,
  });
}

export function useSetup() {
  const enterApp = useEnterApp();
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (body: Schemas["NewAccount"]) =>
      unwrap(api.POST("/api/auth/setup", { body })),
    onSuccess: enterApp,
    // Setup was done meanwhile: the page says so and sign-in opens up.
    onError: (error) => {
      if (!(error instanceof ApiError) || error.status !== 409) return;
      const status: AuthStatus = { setupRequired: false, user: null };
      queryClient.setQueryData(authStatusQuery.queryKey, status);
    },
  });
}

export function useSignOut() {
  const queryClient = useQueryClient();
  const navigate = useNavigate();
  return useMutation({
    mutationFn: () => unwrap(api.POST("/api/auth/logout")),
    onSuccess: () => {
      forgetAccountData(queryClient);
      const status: AuthStatus = { setupRequired: false, user: null };
      queryClient.setQueryData(authStatusQuery.queryKey, status);
      void navigate("/sign-in", { replace: true });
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
