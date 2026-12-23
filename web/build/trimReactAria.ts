import type { Plugin } from "vite";

const DICTIONARY =
  /[\\/]react-(aria|stately|aria-components)[\\/].*[\\/]intlStrings\.mjs$/;
const CREATE_CALENDAR =
  /[\\/]@internationalized[\\/]date[\\/].*[\\/]createCalendar\.mjs$/;

/** A dictionary without the entries of other locales. */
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
 * Leaves out what React Aria never uses in the app's languages: calendars
 * other than the Gregorian one, and in every dictionary the keys of the
 * locales that `optimizeLocales` has emptied.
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
