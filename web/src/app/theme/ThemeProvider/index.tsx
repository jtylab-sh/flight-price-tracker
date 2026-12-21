import { useState, useSyncExternalStore, type ReactNode } from "react";
import { readSetting, writeSetting } from "../../../lib/storage";
import {
  parseThemePreference,
  resolveTheme,
  THEME_STORAGE_KEY,
  type ThemePreference,
} from "../theme";
import { ThemeContext } from "../useTheme";

const darkQuery = window.matchMedia("(prefers-color-scheme: dark)");

function subscribeToSystemTheme(onChange: () => void): () => void {
  darkQuery.addEventListener("change", onChange);
  return () => {
    darkQuery.removeEventListener("change", onChange);
  };
}

const systemPrefersDark = () => darkQuery.matches;

/** "system" leaves the choice to CSS (`color-scheme: light dark`). */
function applyToDocument(preference: ThemePreference): void {
  const root = document.documentElement;
  if (preference === "system") delete root.dataset.theme;
  else root.dataset.theme = preference;
}

export function ThemeProvider({ children }: { children: ReactNode }) {
  const [preference, setPreferenceState] = useState(() =>
    parseThemePreference(readSetting(THEME_STORAGE_KEY)),
  );
  const prefersDark = useSyncExternalStore(
    subscribeToSystemTheme,
    systemPrefersDark,
  );

  const setPreference = (next: ThemePreference) => {
    setPreferenceState(next);
    applyToDocument(next);
    writeSetting(THEME_STORAGE_KEY, next);
  };

  return (
    <ThemeContext
      value={{
        preference,
        theme: resolveTheme(preference, prefersDark),
        setPreference,
      }}
    >
      {children}
    </ThemeContext>
  );
}
