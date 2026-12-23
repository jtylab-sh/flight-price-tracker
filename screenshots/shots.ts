import type { Page } from "playwright";
import type { Language } from "../web/src/app/i18n/language.ts";
import { searchAirline } from "./account.ts";
import { chooseDestination } from "./explore.ts";
import { clickArc, hoverTrip } from "./globe.ts";
import { MAP_HOST } from "./map-host.ts";
import {
  createShownApiKey,
  createShownInvite,
  invites,
  passkeysOff,
  showApiKeys,
  showPeople,
  submitUsedInvite,
} from "./people.ts";
import { LISBON, LISBON_PORTO } from "../scripts/demo.ts";
import { CATALOGS, fillTrip, pickSources, setFilters } from "./trip.ts";

/**
 * Where the server is when a shot is taken. The capture runs the stages in
 * this order on one fresh server: first run (no account yet), then the admin
 * is created and the browser is signed out, then it signs in, then it adds
 * the Madeira trip (id 1) through the Add trip page, then the one-way (2),
 * the open jaw (3) and the open jaw that finds only its way out (4). Last,
 * Travelpayouts is held: it asked to wait an hour, so no later search or
 * check gets it. Then a second person, the guest, joins by invite and
 * signs in with a passkey, and the admin leaves one invite pending: the
 * invite page is taken signed out, the people screen as the admin, and
 * Settings both as the admin (no passkey) and as the guest (one).
 */
export type Stage =
  | "first-run"
  | "signed-out"
  | "signed-in"
  | "with-trip"
  | "all-types"
  | "held"
  | "invited"
  | "accounts"
  | "guest";

export interface Shot {
  /** The start of each file name, for example `trips-empty`. */
  name: string;
  /** The page to open, with its query if any. The capture fails if the app redirects elsewhere. */
  path: string;
  /** The address's fragment, known only during the run, such as an invite's token. */
  hash?: () => string;
  stage: Stage;
  /** What to do on the page before the picture, in the variant's language. */
  prepare?: (page: Page, language: Language) => Promise<void>;
  /**
   * A heading, or a form section's legend, to scroll to the top of the
   * picture, for a lower part of a page.
   */
  scrollTo?: (language: Language) => string;
  /** Console errors this screen is meant to cause; any other fails the capture. */
  expectedErrors?: RegExp;
  /** Hosts the page cannot reach, as URL patterns, for this shot only. */
  block?: string[];
}

/** The server's answer when no source it asks for destinations works. */
const EXPLORE_FAILS = /status of 503 .*\/api\/explore\?/;

/**
 * Every screen we take pictures of, each in light and dark, English and
 * Italian, desktop and phone. To add a screen, add a line here.
 */
export const shots: Shot[] = [
  { name: "setup", path: "/setup", stage: "first-run" },
  { name: "sign-in", path: "/sign-in", stage: "signed-out" },
  { name: "trips-empty", path: "/trips", stage: "signed-in" },
  { name: "settings", path: "/settings", stage: "signed-in" },
  { name: "explore-start", path: "/explore", stage: "signed-in" },
  {
    name: "trip-new",
    path: "/trips/new",
    stage: "signed-in",
    prepare: fillTrip,
  },
  {
    name: "trip-new-one-way",
    path: "/trips/new",
    stage: "signed-in",
    prepare: (page, language) => fillTrip(page, language, LISBON),
  },
  {
    name: "trip-new-open-jaw",
    path: "/trips/new",
    stage: "signed-in",
    prepare: (page, language) => fillTrip(page, language, LISBON_PORTO),
  },
  {
    name: "trip-new-filters",
    path: "/trips/new",
    stage: "signed-in",
    prepare: setFilters,
    scrollTo: (language) => CATALOGS[language].filters.title,
  },
  {
    name: "trip-new-sources",
    path: "/trips/new",
    stage: "signed-in",
    prepare: pickSources,
    scrollTo: (language) => CATALOGS[language].tripForm.more,
  },
  { name: "trips", path: "/trips", stage: "with-trip" },
  { name: "trip", path: "/trips/1", stage: "with-trip" },
  {
    name: "trip-sources",
    path: "/trips/1",
    stage: "with-trip",
    scrollTo: (language) => CATALOGS[language].sources.title,
  },
  {
    name: "settings-airlines",
    path: "/settings",
    stage: "with-trip",
    prepare: searchAirline,
    scrollTo: (language) => CATALOGS[language].airlines.title,
  },
  {
    name: "settings-sources",
    path: "/settings",
    stage: "with-trip",
    scrollTo: (language) => CATALOGS[language].sources.title,
  },
  {
    name: "trips-hover",
    path: "/trips",
    stage: "with-trip",
    prepare: hoverTrip,
  },
  {
    name: "trips-arc-click",
    path: "/trips",
    stage: "with-trip",
    prepare: clickArc,
  },
  { name: "trips-types", path: "/trips", stage: "all-types" },
  { name: "trip-one-way", path: "/trips/2", stage: "all-types" },
  { name: "trip-open-jaw", path: "/trips/3", stage: "all-types" },
  { name: "trip-one-legged", path: "/trips/4", stage: "all-types" },
  { name: "explore", path: "/explore", stage: "with-trip" },
  {
    name: "explore-chosen",
    path: "/explore",
    stage: "with-trip",
    prepare: chooseDestination,
    scrollTo: (language) => CATALOGS[language].explore.ranking,
  },
  { name: "explore-nothing", path: "/explore?price=1", stage: "with-trip" },
  // The fake Travelpayouts fails for Fiumicino.
  {
    name: "explore-failing",
    path: "/explore?from=FCO",
    stage: "with-trip",
    expectedErrors: EXPLORE_FAILS,
  },
  // The fake Travelpayouts asks to wait an hour for Ciampino.
  {
    name: "explore-held",
    path: "/explore?from=CIA",
    stage: "held",
    expectedErrors: EXPLORE_FAILS,
  },
  {
    name: "invite",
    path: "/invite",
    hash: () => invites.pending,
    stage: "invited",
    prepare: async (page, language) => {
      const name = CATALOGS[language].auth.inviteTitle;
      await page.getByRole("heading", { name, exact: true }).waitFor();
    },
  },
  {
    name: "invite-used",
    path: "/invite",
    hash: () => invites.used,
    stage: "invited",
    prepare: submitUsedInvite,
    // The server's refusal of the used invite.
    expectedErrors: /status of 401 .*\/api\/auth\/accept-invite/,
  },
  {
    name: "people",
    path: "/settings/people",
    stage: "accounts",
    prepare: showPeople,
  },
  {
    name: "people-invite",
    path: "/settings/people",
    stage: "accounts",
    prepare: createShownInvite,
    scrollTo: (language) => CATALOGS[language].people.invites,
  },
  {
    name: "settings-passkeys",
    path: "/settings",
    stage: "accounts",
    scrollTo: (language) => CATALOGS[language].passkeys.title,
  },
  {
    name: "settings-passkeys-off",
    path: "/settings",
    stage: "accounts",
    prepare: passkeysOff,
    scrollTo: (language) => CATALOGS[language].passkeys.title,
  },
  {
    name: "settings-passkey",
    path: "/settings",
    stage: "guest",
    scrollTo: (language) => CATALOGS[language].passkeys.title,
  },
  {
    name: "settings-api-keys",
    path: "/settings",
    stage: "guest",
    prepare: showApiKeys,
    scrollTo: (language) => CATALOGS[language].apiKeys.title,
  },
  {
    name: "settings-api-key-new",
    path: "/settings",
    stage: "guest",
    prepare: createShownApiKey,
    scrollTo: (language) => CATALOGS[language].apiKeys.kind,
  },
  {
    name: "trips-offline",
    path: "/trips",
    stage: "with-trip",
    block: [MAP_HOST],
  },
];
