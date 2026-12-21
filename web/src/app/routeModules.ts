// Route code loaders, shared by the router (lazy routes) and the navigation
// (preload on hover, focus or touch). Each import() is one chunk.
export const loadTripsPage = () => import("../features/trips/routes/TripsPage");
export const loadSettingsPage = () =>
  import("../features/settings/routes/SettingsPage");
export const loadNotFoundPage = () => import("./shell/NotFoundPage");
