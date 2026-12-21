export const LANGUAGES = ["en", "it"] as const;
export type Language = (typeof LANGUAGES)[number];

export const LANGUAGE_STORAGE_KEY = "fpt.language";
const FALLBACK: Language = "en";

function toLanguage(tag: string | null | undefined): Language | undefined {
  const base = tag?.split("-")[0]?.toLowerCase();
  return LANGUAGES.find((language) => language === base);
}

/** The saved choice first, then the browser's languages in order, then English. */
export function detectLanguage(
  saved: string | null,
  browserLanguages: readonly string[],
): Language {
  return (
    toLanguage(saved) ??
    browserLanguages.map(toLanguage).find(Boolean) ??
    FALLBACK
  );
}
