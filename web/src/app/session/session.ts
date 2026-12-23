import {
  useMutation,
  useQueryClient,
  type QueryClient,
} from "@tanstack/react-query";
import { useNavigate } from "react-router";
import { ApiError, api, unwrap, type Schemas } from "../../api";
import { logger } from "../../lib/logger";
import { useLanguage } from "../i18n/useLanguage";
import { focusPageState } from "../shell/Shell";
import {
  authStatusQuery,
  forgetAccountData,
  leaveAccount,
  type User,
} from "./authStatus";

/** Sets who is signed in, or nobody; whether passkeys work stays as it was. */
function setUser(queryClient: QueryClient, user: User | null) {
  queryClient.setQueryData(authStatusQuery.queryKey, (status) => ({
    setupRequired: false,
    user,
    passkeys: status?.passkeys ?? false,
  }));
}

/** Remembers the account, takes its language and opens the app. */
export function useEnterApp() {
  const queryClient = useQueryClient();
  const navigate = useNavigate();
  const { setLanguage } = useLanguage();
  return (user: User) => {
    forgetAccountData(queryClient);
    setUser(queryClient, user);
    setLanguage(user.locale);
    void navigate("/trips", { replace: true, state: focusPageState });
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

export function useAcceptInvite() {
  const enterApp = useEnterApp();
  return useMutation({
    mutationFn: (body: Schemas["InvitedAccount"]) =>
      unwrap(api.POST("/api/auth/accept-invite", { body })),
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
      setUser(queryClient, null);
    },
  });
}

/** Signs out and goes to sign-in, or to `next`. */
export function useSignOut(next = "/sign-in") {
  const queryClient = useQueryClient();
  const navigate = useNavigate();
  return useMutation({
    mutationFn: () => unwrap(api.POST("/api/auth/logout")),
    onSuccess: () =>
      leaveAccount(queryClient, () => navigate(next, { replace: true })),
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
