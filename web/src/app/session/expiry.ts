import { api } from "../../api";
import { queryClient } from "../queryClient";
import { authStatusQuery, forgetAccountData } from "./authStatus";

// Here a 401 means a wrong password or setup code, not an ended session.
const SIGN_IN_PATHS = ["/api/auth/login", "/api/auth/setup"];

/** Whether an answer says the session is gone (expired, or ended elsewhere). */
export function endsSession(status: number, schemaPath: string): boolean {
  return status === 401 && !SIGN_IN_PATHS.includes(schemaPath);
}

/**
 * When any API call finds the session gone, the app forgets the account and
 * goes to sign-in, so it never looks signed in when it is not.
 */
export function handleExpiredSessions(goToSignIn: () => Promise<void>): void {
  api.use({
    onResponse({ response, schemaPath }) {
      if (!endsSession(response.status, schemaPath)) return;
      forgetAccountData(queryClient);
      queryClient.setQueryData(
        authStatusQuery.queryKey,
        (status) => status && { ...status, user: null },
      );
      void goToSignIn();
    },
  });
}
