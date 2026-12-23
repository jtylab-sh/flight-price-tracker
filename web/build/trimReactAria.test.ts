import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { LANGUAGES } from "../src/app/i18n/language.ts";
import { REACT_ARIA_LOCALES } from "./config.ts";
import { keepLocales } from "./trimReactAria.ts";

describe("trimReactAria", () => {
  it("keeps the app's languages in React Aria's own dictionary", () => {
    const components = createRequire(import.meta.url).resolve(
      "react-aria-components",
    );
    const code = readFileSync(
      join(components, "../../private/intlStrings.mjs"),
      "utf8",
    );
    const kept = keepLocales(code, REACT_ARIA_LOCALES).match(/"..-..":/g);
    expect(kept).toEqual(['"en-US":', '"it-IT":']);
  });

  // The other calendars are left out of the build.
  it("has only languages with the Gregorian calendar", () => {
    for (const language of LANGUAGES) {
      const { calendar } = new Intl.DateTimeFormat(language).resolvedOptions();
      expect(calendar).toBe("gregory");
    }
  });
});
