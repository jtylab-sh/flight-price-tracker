/** A part of the Settings page. */
export type SettingsPart =
  | "notifications"
  | "airlines"
  | "passkeys"
  | "apiKeys"
  | "sources"
  | "people"
  | "account";

/**
 * The parts of Settings, in order. Everyone's own settings for everyone;
 * the server's (its price sources and their use, and the people on it)
 * only for the admin, who runs it.
 */
export const settingsSections = (isAdmin: boolean): SettingsPart[] => [
  "notifications",
  "airlines",
  "passkeys",
  "apiKeys",
  ...(isAdmin ? (["sources", "people"] as const) : []),
  "account",
];
