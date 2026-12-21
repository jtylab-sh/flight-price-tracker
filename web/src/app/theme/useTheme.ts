import { createContext, use } from "react";
import type { Theme, ThemePreference } from "./theme";

export interface ThemeContextValue {
  preference: ThemePreference;
  /** What is on screen now, with "system" resolved. */
  theme: Theme;
  setPreference: (preference: ThemePreference) => void;
}

export const ThemeContext = createContext<ThemeContextValue | null>(null);

export function useTheme(): ThemeContextValue {
  const value = use(ThemeContext);
  if (!value) throw new Error("useTheme needs a ThemeProvider");
  return value;
}
