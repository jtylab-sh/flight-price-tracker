import { createContext, use } from "react";
import type { Language } from "./language";

export interface LanguageContextValue {
  language: Language;
  /** Loads the language's catalog, then switches; the old text stays until then. */
  setLanguage: (language: Language) => void;
}

export const LanguageContext = createContext<LanguageContextValue | null>(null);

export function useLanguage(): LanguageContextValue {
  const value = use(LanguageContext);
  if (!value) throw new Error("useLanguage needs a LanguageProvider");
  return value;
}
