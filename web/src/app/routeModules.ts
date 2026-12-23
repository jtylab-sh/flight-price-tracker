// Route code loaders, shared by the router (lazy routes) and the navigation
// (preload on hover, focus or touch). Each import() is one chunk.
export const loadTripsPage = () => import("../features/trips/routes/TripsPage");
export const loadTripPage = () => import("../features/trips/routes/TripPage");
export const loadNewTripPage = () =>
  import("../features/trips/routes/NewTripPage");
export const loadEditTripPage = () =>
  import("../features/trips/routes/EditTripPage");
export const loadExplorePage = () =>
  import("../features/explore/routes/ExplorePage");
export const loadSettingsPage = () =>
  import("../features/settings/routes/SettingsPage");
export const loadSignInPage = () =>
  import("../features/auth/routes/SignInPage");
export const loadSetupPage = () => import("../features/auth/routes/SetupPage");
export const loadInvitePage = () =>
  import("../features/auth/routes/InvitePage");
export const loadPeoplePage = () =>
  import("../features/people/routes/PeoplePage");
export const loadNotFoundPage = () => import("./shell/NotFoundPage");
