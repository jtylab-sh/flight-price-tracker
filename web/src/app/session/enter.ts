import { useMutation, useQueryClient } from "@tanstack/react-query";
import { useRef } from "react";
import { useNavigate } from "react-router";
import { ApiError, api, isUnanswered, unwrap, type Schemas } from "../../api";
import { useLanguage } from "../i18n/useLanguage";
import { focusPageState } from "../shell/Shell";
import { authStatusQuery, type User } from "./authStatus";
import { linkedPage } from "./guard";
import { changeSession, setSignedIn, startOver, tabs } from "./watch";

// The ways into an account. Apart from the way out (`session.ts`), so that
// Settings does not download them.

/** Remembers the account, takes its language and opens the app. */
export function useEnterApp() {
  const queryClient = useQueryClient();
  const navigate = useNavigate();
  const { setLanguage } = useLanguage();
  return (user: User) => {
    tabs.postMessage(user);
    // Whose page this is, when their session ended and it asked to sign in.
    const owner = queryClient.getQueryData(authStatusQuery.queryKey)?.user;
    if (owner && owner.id !== user.id) {
      startOver("/trips");
      return;
    }
    setSignedIn(user);
    setLanguage(user.locale);
    if (!owner)
      void navigate(linkedPage(), { replace: true, state: focusPageState });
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
  const unanswered = useRef(false);
  return useMutation({
    mutationFn: async (body: Schemas["InvitedAccount"]) => {
      try {
        return await unwrap(api.POST("/api/auth/accept-invite", { body }));
      } catch (error) {
        // An earlier try may have made the account and lost its answer: then
        // the invite is used up, and this name and password sign in.
        const refused = error instanceof ApiError && error.status === 401;
        if (!unanswered.current || !refused) throw error;
        const { username, password } = body;
        const own = { body: { username, password } };
        return await unwrap(api.POST("/api/auth/login", own));
      }
    },
    onSuccess: enterApp,
    onError: (error) => {
      unanswered.current ||= isUnanswered(error);
    },
  });
}

export function useSetup() {
  const enterApp = useEnterApp();
  return useMutation({
    mutationFn: (body: Schemas["NewAccount"]) =>
      unwrap(api.POST("/api/auth/setup", { body })),
    onSuccess: enterApp,
    // Setup was done meanwhile: the page says so and sign-in opens up.
    onError: (error) => {
      if (error instanceof ApiError && error.status === 409)
        changeSession({ setupRequired: false });
    },
  });
}
