import type { ComponentType } from "react";
import { createBrowserRouter, redirect } from "react-router";
import {
  loadNotFoundPage,
  loadSettingsPage,
  loadSetupPage,
  loadSignInPage,
  loadTripsPage,
} from "./routeModules";
import { handleExpiredSessions } from "./session/expiry";
import { guard } from "./session/guard";
import { RouteError } from "./shell/RouteError";
import { Shell } from "./shell/Shell";
import { ShellSkeleton } from "./shell/ShellSkeleton";

/** A lazy page: its code loads in parallel with the rest of the navigation. */
const page = (load: () => Promise<ComponentType>) => ({
  lazy: { Component: load },
});

// The guards and the shell are not lazy: they decide and draw the first
// paint. The error page is not lazy either: it must still render when a
// chunk fails to download.
export const router = createBrowserRouter([
  {
    path: "/",
    ErrorBoundary: RouteError,
    // While the session and the first page load: an outline of the app.
    HydrateFallback: ShellSkeleton,
    children: [
      {
        path: "setup",
        loader: guard("setup"),
        ...page(async () => (await loadSetupPage()).SetupPage),
      },
      {
        path: "sign-in",
        loader: guard("sign-in"),
        ...page(async () => (await loadSignInPage()).SignInPage),
      },
      {
        Component: Shell,
        loader: guard("app"),
        children: [
          {
            ErrorBoundary: RouteError,
            children: [
              { index: true, loader: () => redirect("/trips") },
              {
                path: "trips",
                ...page(async () => (await loadTripsPage()).TripsPage),
              },
              {
                path: "settings",
                ...page(async () => (await loadSettingsPage()).SettingsPage),
              },
              {
                path: "*",
                ...page(async () => (await loadNotFoundPage()).NotFoundPage),
              },
            ],
          },
        ],
      },
    ],
  },
]);

handleExpiredSessions(() => router.navigate("/sign-in", { replace: true }));
