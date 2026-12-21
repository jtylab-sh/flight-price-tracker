import { redirect } from "react-router";
import { queryClient } from "../queryClient";
import { authStatusQuery, type AuthStatus } from "./authStatus";

/** The three kinds of route: first-run setup, sign-in, and the app itself. */
export type Area = "setup" | "sign-in" | "app";

/** Where someone opening `area` belongs instead, or null if they may stay. */
export function redirectFor(status: AuthStatus, area: Area): string | null {
  if (status.setupRequired) return area === "setup" ? null : "/setup";
  if (!status.user) return area === "sign-in" ? null : "/sign-in";
  return area === "app" ? null : "/trips";
}

/** A route loader that redirects before anything of the route renders. */
export function guard(area: Area) {
  return async () => {
    const status = await queryClient.query(authStatusQuery);
    const target = redirectFor(status, area);
    return target === null ? null : redirect(target);
  };
}
