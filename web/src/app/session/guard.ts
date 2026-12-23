import { redirect, type LoaderFunctionArgs } from "react-router";
import { queryClient } from "../queryClient";
import { authStatusQuery, type AuthStatus } from "./authStatus";

/** The three kinds of route: first-run setup, sign-in, and the app itself. */
export type Area = "setup" | "sign-in" | "app";

/** Where someone opening `url` in `area` belongs instead, or null if they may stay. */
export function redirectFor(
  status: AuthStatus,
  area: Area,
  { pathname, search }: URL,
): string | null {
  if (status.setupRequired) return area === "setup" ? null : "/setup";
  if (!status.user)
    return area === "sign-in"
      ? null
      : `/sign-in?next=${encodeURIComponent(pathname + search)}`;
  // The sign-in page tells who signed in elsewhere.
  if (area === "sign-in" && search === "?elsewhere") return null;
  return area === "app" ? null : "/trips";
}

/** A route loader that redirects before anything of the route renders. */
export function guard(area: Area) {
  return async ({ request }: LoaderFunctionArgs) => {
    const status = await queryClient.query(authStatusQuery);
    const target = redirectFor(status, area, new URL(request.url));
    return target === null ? null : redirect(target);
  };
}
