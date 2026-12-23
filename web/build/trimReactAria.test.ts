import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { LANGUAGES } from "../src/app/i18n/language.ts";
import { REACT_ARIA_LOCALES } from "./config.ts";
import { CREATE_CALENDAR, DICTIONARY, keepLocales } from "./trimReactAria.ts";

const resolve = createRequire(import.meta.url).resolve;

describe("trimReactAria", () => {
  it("keeps the app's languages in React Aria's own dictionary", () => {
    const dictionary = join(
      resolve("react-aria-components"),
      "../../private/intlStrings.mjs",
    );
    expect(dictionary).toMatch(DICTIONARY);
    const code = readFileSync(dictionary, "utf8");
    const kept = keepLocales(code, REACT_ARIA_LOCALES).match(/"..-..":/g);
    expect(kept).toEqual(['"en-US":', '"it-IT":']);
  });

  it("finds the module that brings in every calendar", () => {
    const module = join(
      resolve("@internationalized/date"),
      "../private/createCalendar.mjs",
    );
    expect(module).toMatch(CREATE_CALENDAR);
    const code = readFileSync(module, "utf8");
    expect(code).toContain("./calendars/GregorianCalendar.mjs");
    expect(code).toMatch(/export \{.*\bas createCalendar\b/);
  });

  // The other calendars are left out of the build.
  it("has only languages with the Gregorian calendar", () => {
    for (const language of LANGUAGES) {
      const { calendar } = new Intl.DateTimeFormat(language).resolvedOptions();
      expect(calendar).toBe("gregory");
    }
  });
});
