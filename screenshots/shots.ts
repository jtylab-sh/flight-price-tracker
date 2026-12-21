/**
 * Where the server is when a shot is taken. The capture runs the stages in
 * this order on one fresh server: first run (no account yet), then the admin
 * is created and the browser is signed out, then it signs in.
 */
export type Stage = "first-run" | "signed-out" | "signed-in";

export interface Shot {
  /** The start of each file name, for example `trips-empty`. */
  name: string;
  /** The page to open. The capture fails if the app redirects elsewhere. */
  path: string;
  stage: Stage;
}

/**
 * Every screen we take pictures of, each in light and dark, English and
 * Italian, desktop and phone. To add a screen, add a line here.
 */
export const shots: Shot[] = [
  { name: "setup", path: "/setup", stage: "first-run" },
  { name: "sign-in", path: "/sign-in", stage: "signed-out" },
  { name: "trips-empty", path: "/trips", stage: "signed-in" },
  { name: "settings", path: "/settings", stage: "signed-in" },
];
