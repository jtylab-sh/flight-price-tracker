import { createTranslator } from "use-intl/core";
import { afterEach, describe, expect, it, vi } from "vitest";
import { compileCatalog } from "../../../build/icuMessages";
import type { Language } from "../../app/i18n/language";
import en from "../../app/i18n/messages/en.json";
import it_ from "../../app/i18n/messages/it.json";
import {
  filterParts,
  filterSummary,
  localWeek,
  type TripFilters,
  type Weekday,
} from "./filters";

// A day a newer server may send.
const someday = "someday" as unknown as Weekday;
const none: TripFilters = {
  maxStops: null,
  maxTravelMinutes: null,
  departureWeekdays: [],
  returnWeekdays: [],
  passengers: 1,
};
const weekend: TripFilters = {
  maxStops: 0,
  maxTravelMinutes: 360,
  departureWeekdays: ["saturday", "friday"],
  returnWeekdays: [],
  passengers: 2,
};

// As the built app formats them: catalogs compiled, the format-only module.
const summaryOf = (catalog: typeof en, locale: Language) => {
  const messages = compileCatalog(catalog) as unknown as typeof en;
  const t = createTranslator({
    locale,
    messages,
    namespace: "filters.summary",
  });
  return (filters: TripFilters) => filterSummary(filters, locale, t);
};

describe("localWeek", () => {
  it("starts the week as the locale does, like the calendar", () => {
    expect(localWeek("en")[0]).toBe("sunday");
    expect(localWeek("it")[0]).toBe("monday");
    expect(localWeek("it")).toHaveLength(7);
  });

  describe("without the browser's week info", () => {
    afterEach(() => {
      vi.unstubAllGlobals();
    });

    it("goes by the region", () => {
      // A Locale as older browsers have it, without getWeekInfo.
      const { Locale } = Intl;
      vi.stubGlobal("Intl", {
        ...Intl,
        Locale: class extends Locale {
          getWeekInfo = undefined;
        },
      });
      expect(localWeek("en")[0]).toBe("sunday");
      expect(localWeek("en-GB")[0]).toBe("monday");
      expect(localWeek("it")[0]).toBe("monday");
      expect(localWeek("ar-EG")[0]).toBe("saturday");
    });
  });
});

describe("filterParts", () => {
  it("has nothing for a trip without limits for one person", () => {
    expect(filterParts(none, "en")).toEqual([]);
    expect(filterParts({ ...none, passengers: null }, "en")).toEqual([]);
  });

  it("takes no days and all seven days as any day", () => {
    const all = localWeek("en");
    expect(filterParts({ ...none, returnWeekdays: all }, "en")).toEqual([]);
  });

  it("orders the days by the locale's week, and keeps days it does not know", () => {
    const days: Weekday[] = ["sunday", "monday", someday];
    const parts = (locale: string) =>
      filterParts({ ...none, departureWeekdays: days }, locale);
    expect(parts("en")).toEqual([
      { key: "leave", days: ["sunday", "monday", "other"] },
    ]);
    expect(parts("it")).toEqual([
      { key: "leave", days: ["monday", "sunday", "other"] },
    ]);
    expect(filterParts({ ...none, returnWeekdays: [someday] }, "en")).toEqual([
      { key: "back", days: ["other"] },
    ]);
  });
});

describe("filterSummary", () => {
  it("says every filter in one line", () => {
    expect(summaryOf(en, "en")(weekend)).toBe(
      "Direct only, up to 6 hr, leave Fri or Sat, 2 passengers",
    );
    expect(summaryOf(it_, "it")(weekend)).toBe(
      "Solo voli diretti, fino a 6 h, partenza ven o sab, 2 passeggeri",
    );
  });

  it("is null without filters, and words unknown days neutrally", () => {
    const summary = summaryOf(en, "en");
    expect(summary(none)).toBe(null);
    const back = { ...none, returnWeekdays: [someday] };
    expect(summary({ ...back, maxStops: 1 })).toBe(
      "Up to 1 stop, back another day",
    );
  });
});
