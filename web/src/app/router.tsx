import type { ComponentType } from "react";
import { createBrowserRouter } from "react-router";
import { inviteLoader } from "../features/auth/invite";
import { exploreLoader } from "../features/explore/loaders";
import { peopleLoader } from "../features/people/loaders";
import { settingsLoader } from "../features/settings/loaders";
import {
  editTripLoader,
  newTripLoader,
  start,
  tripLoader,
  tripsLoader,
} from "../features/trips/loaders";
import { loadPage } from "./loadPage";
import {
  loadEditTripPage,
  loadExplorePage,
  loadInvitePage,
  loadNewTripPage,
  loadNotFoundPage,
  loadPeoplePage,
  loadSettingsPage,
  loadSetupPage,
  loadSignInPage,
  loadTripPage,
  loadTripsPage,
} from "./routeModules";
import { guard, linkWaiting } from "./session/guard";
import { ELSEWHERE, startOver, watchSession } from "./session/watch";
import { RouteError } from "./shell/RouteError";
import { Shell } from "./shell/Shell";
import { ShellSkeleton } from "./shell/ShellSkeleton";

/** A lazy page: its code loads in parallel with the rest of the navigation. */
const page = (load: () => Promise<ComponentType>) => ({
  lazy: { Component: () => loadPage(load) },
});

// The router gives a key to every page it goes to, and `ScrollRestoration`
// keeps a page's place under it. Pages opened by their address would share
// one, and start where another was left; a reload keeps the entry and its key.
if (!history.state) history.replaceState({ key: String(Date.now()) }, "");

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
        path: "invite",
        loader: inviteLoader,
        ...page(async () => (await loadInvitePage()).InvitePage),
      },
      {
        Component: Shell,
        loader: guard("app"),
        children: [
          {
            ErrorBoundary: RouteError,
            children: [
              {
                index: true,
                loader: (args) => {
                  // While the guards ask who it is, not after. They send
                  // someone signed in to the trips, anyone else to sign-in.
                  tripsLoader();
                  start(loadTripsPage());
                  return guard("sign-in")(args);
                },
              },
              {
                path: "trips",
                children: [
                  {
                    index: true,
                    loader: tripsLoader,
                    ...page(async () => (await loadTripsPage()).TripsPage),
                  },
                  {
                    path: "new",
                    loader: newTripLoader,
                    ...page(async () => (await loadNewTripPage()).NewTripPage),
                  },
                  {
                    path: ":id",
                    loader: tripLoader,
                    ...page(async () => (await loadTripPage()).TripPage),
                  },
                  {
                    path: ":id/edit",
                    loader: editTripLoader,
                    ...page(
                      async () => (await loadEditTripPage()).EditTripPage,
                    ),
                  },
                ],
              },
              {
                path: "explore",
                loader: exploreLoader,
                ...page(async () => (await loadExplorePage()).ExplorePage),
              },
              {
                path: "settings",
                loader: settingsLoader,
                ...page(async () => (await loadSettingsPage()).SettingsPage),
              },
              {
                path: "settings/people",
                loader: peopleLoader,
                ...page(async () => (await loadPeoplePage()).PeoplePage),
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

// Someone signed in elsewhere: on to the page a link asked for, as a new page
// in the language of that account; else sign-in says who it was.
watchSession(() => {
  const link = linkWaiting();
  if (link) startOver(link);
  else void router.navigate(ELSEWHERE, { replace: true });
});
