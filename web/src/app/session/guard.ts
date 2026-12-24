import { redirect, type LoaderFunctionArgs } from "react-router";
import { queryClient } from "../queryClient";
import { authStatusQuery, type AuthStatus } from "./authStatus";
import { ELSEWHERE } from "./watch";

/** The three kinds of route: first-run setup, sign-in, and the app itself. */
export type Area = "setup" | "sign-in" | "app";

/** Where someone in `area` belongs instead, or null if they may stay. */
export function redirectFor(status: AuthStatus, area: Area): string | null {
  if (status.setupRequired) return area === "setup" ? null : "/setup";
  if (!status.user) return area === "sign-in" ? null : "/sign-in";
  return area === "app" ? null : "/trips";
}

const [opening] = performance.getEntriesByType(
  "navigation",
) as PerformanceNavigationTiming[];
let linked = "/trips";

/** Where signing in leads: to the page a link asked for, else to the list. */
export const linkedPage = () => linked;

/** A route loader that redirects before anything of the route renders. */
export function guard(area: Area) {
  return async ({ request }: LoaderFunctionArgs) => {
    const { pathname, search } = new URL(request.url);
    const status = await queryClient.query(authStatusQuery);
    const target = redirectFor(status, area);
    // The sign-in page says who signed in elsewhere; `/` has nothing to show.
    const isTold = area === "sign-in" && search === ELSEWHERE;
    if (target === null || (isTold && pathname !== "/")) return null;
    // Not after Back or a reload: signing out reloads, and either may bring
    // up the address of the person before. The router refuses an address that
    // starts with two slashes.
    const address = pathname.replace(/^\/+/, "/");
    if (
      target === "/sign-in" &&
      address !== "/" &&
      opening?.type === "navigate"
    )
      linked = address + search;
    return redirect(target);
  };
}
