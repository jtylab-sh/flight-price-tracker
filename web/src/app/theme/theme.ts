export const THEME_PREFERENCES = ["system", "light", "dark"] as const;
export type ThemePreference = (typeof THEME_PREFERENCES)[number];
export type Theme = "light" | "dark";

// index.html reads the same key before the first paint.
export const THEME_STORAGE_KEY = "fpt.theme";

/** A stored value back to a preference; anything unknown means "system". */
export function parseThemePreference(stored: string | null): ThemePreference {
  return (
    THEME_PREFERENCES.find((preference) => preference === stored) ?? "system"
  );
}

export function resolveTheme(
  preference: ThemePreference,
  systemPrefersDark: boolean,
): Theme {
  if (preference !== "system") return preference;
  return systemPrefersDark ? "dark" : "light";
}
