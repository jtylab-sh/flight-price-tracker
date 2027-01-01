/** A page that `index.html` starts to load before the app's scripts run. */
export interface FirstPage {
  /** A pattern for its address. Its first group is the trip's id, if any. */
  address: string;
  /** What its route loads (`routeModules.ts`). A walk holds it to that. */
  module: string;
  /**
   * The server's answers its route asks for as it opens: those of its loader
   * and of the guard. A test holds them against the router.
   */
  reads: string[];
}

const STATUS = "/api/auth/status";
const SERVER = "/api/server";
const TRIPS = "/api/trips";
const TRIP = "/api/trips/{id}";
const NOTIFICATIONS = "/api/me/notifications";

/**
 * The pages people open by their address. The build writes them into
 * `index.html` with the names of their files (`build/firstPages.ts`). An
 * address that is not here loads as the router asks.
 */
export const FIRST_PAGES: FirstPage[] = [
  {
    address: "^/(trips)?$",
    module: "src/features/trips/routes/TripsPage/index.tsx",
    reads: [STATUS, TRIPS, SERVER],
  },
  {
    address: "^/trips/new$",
    module: "src/features/trips/routes/NewTripPage/index.tsx",
    reads: [STATUS, SERVER, NOTIFICATIONS],
  },
  {
    address: "^/trips/([1-9]\\d{0,14})$",
    module: "src/features/trips/routes/TripPage/index.tsx",
    reads: [STATUS, TRIP, SERVER],
  },
  {
    address: "^/trips/([1-9]\\d{0,14})/edit$",
    module: "src/features/trips/routes/EditTripPage/index.tsx",
    reads: [STATUS, TRIP, SERVER, NOTIFICATIONS],
  },
  {
    address: "^/explore$",
    module: "src/features/explore/routes/ExplorePage/index.tsx",
    reads: [STATUS, SERVER, TRIPS],
  },
  {
    address: "^/settings$",
    module: "src/features/settings/routes/SettingsPage/index.tsx",
    reads: [STATUS, NOTIFICATIONS, "/api/me/blocked-airlines", SERVER],
  },
  {
    address: "^/sign-in$",
    module: "src/features/auth/routes/SignInPage/index.tsx",
    reads: [STATUS],
  },
];
