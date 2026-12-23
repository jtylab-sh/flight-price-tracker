import type { Plugin } from "vite";

export const DICTIONARY =
  /[\\/]react-(aria|stately|aria-components)[\\/].*[\\/]intlStrings\.mjs$/;
export const CREATE_CALENDAR =
  /[\\/]@internationalized[\\/]date[\\/].*[\\/]createCalendar\.mjs$/;

/**
 * A dictionary without the entries of other locales. Nothing imports their
 * texts then, and the bundler drops them.
 */
export function keepLocales(code: string, locales: readonly string[]): string {
  return code.replace(
    /^ *"([a-z]{2}-[A-Z]{2})": .*\n/gm,
    (entry, locale: string) => (locales.includes(locale) ? entry : ""),
  );
}

const GREGORIAN_ONLY = `
import { GregorianCalendar } from "./calendars/GregorianCalendar.mjs";
export const createCalendar = () => new GregorianCalendar();
`;

/**
 * Leaves out what React Aria never uses in the app's languages: its texts in
 * 32 other locales, and the calendars other than the Gregorian one.
 */
export function trimReactAria(locales: readonly string[]): Plugin {
  return {
    name: "trim-react-aria",
    transform: {
      filter: { id: [DICTIONARY, CREATE_CALENDAR] },
      handler: (code, id) => ({
        code: DICTIONARY.test(id) ? keepLocales(code, locales) : GREGORIAN_ONLY,
        map: null,
      }),
    },
  };
}
