// The seed colour of the approved mocks; every colour role is derived from it.
export const SEED_COLOR = "#3a5bc7";

// The languages of src/app/i18n/language.ts, as React Aria names them.
export const REACT_ARIA_LOCALES = ["en-US", "it-IT"];

// Catalogs are compiled at build time (build/icuMessages.ts), so use-intl's
// format-only module replaces the one with the ICU parser.
export const FORMAT_ONLY_ALIAS = {
  find: /^use-intl\/format-message$/,
  replacement: "use-intl/format-message/format-only",
};
