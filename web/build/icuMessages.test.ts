import { createTranslator } from "use-intl/core";
import { describe, expect, it } from "vitest";
import { compileCatalog } from "./icuMessages.ts";

// Runs the production path: a catalog compiled as in the build, formatted by
// use-intl's format-only module (aliased in vitest.config.ts as in the build).
describe("precompiled catalogs", () => {
  const catalog = {
    trips: { count: "{count, plural, one {# viaggio} other {# viaggi}}" },
    hello: "Ciao {name}",
  };
  // Compiled values are no longer strings; the keys stay the same.
  const messages = compileCatalog(catalog) as unknown as typeof catalog;

  it("format arguments and plurals without the ICU parser", () => {
    const t = createTranslator({ locale: "it", messages });
    expect(t("hello", { name: "Sara" })).toBe("Ciao Sara");
    expect(t("trips.count", { count: 1 })).toBe("1 viaggio");
    expect(t("trips.count", { count: 3 })).toBe("3 viaggi");
  });
});
