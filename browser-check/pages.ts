/**
 * Every path of the web app's router (`web/src/app/router.tsx`) and the walk
 * that opens it. A unit test of the web app fails when the router has a path
 * that is not here.
 */
export const PAGES: Record<string, `${string}.walk.ts`> = {
  "/": "pages.walk.ts",
  // Only its redirect: the seeded server already has its first account.
  "/setup": "sign-in.walk.ts",
  "/sign-in": "sign-in.walk.ts",
  "/invite": "invite.walk.ts",
  "/trips": "pages.walk.ts",
  "/trips/new": "add-trip.walk.ts",
  "/trips/:id": "add-trip.walk.ts",
  "/trips/:id/edit": "edit-trip.walk.ts",
  "/explore": "explore.walk.ts",
  "/settings": "settings.walk.ts",
  "/settings/people": "people.walk.ts",
  "/*": "pages.walk.ts",
};
