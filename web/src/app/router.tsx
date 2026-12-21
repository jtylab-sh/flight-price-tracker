import type { ComponentType } from "react";
import { createBrowserRouter, redirect } from "react-router";
import {
  loadNotFoundPage,
  loadSettingsPage,
  loadTripsPage,
} from "./routeModules";
import { PageSkeleton } from "./shell/PageSkeleton";
import { RouteError } from "./shell/RouteError";
import { Shell } from "./shell/Shell";

/** A lazy page: its code loads in parallel with the rest of the navigation. */
const page = (load: () => Promise<ComponentType>) => ({
  lazy: { Component: load },
});

// The shell and the error page are not lazy: the shell is the first paint, and
// the error page must still render when a chunk fails to download.
export const router = createBrowserRouter([
  {
    path: "/",
    Component: Shell,
    ErrorBoundary: RouteError,
    children: [
      {
        // Until the first page's redirect and code are ready, the shell shows
        // a skeleton where the page goes.
        HydrateFallback: PageSkeleton,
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
]);
