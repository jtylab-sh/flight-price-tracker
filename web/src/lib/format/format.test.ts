import { describe, expect, it } from "vitest";
import {
  formatDate,
  formatDateRange,
  formatDistance,
  formatList,
  formatPrice,
  formatRegion,
  formatRelativeTime,
  pluralCategory,
} from ".";

// Intl puts no-break spaces in some formats; compare with plain spaces.
const plain = (text: string) => text.replace(/\s/gu, " ");

describe("formatPrice", () => {
  it("turns minor units into the currency's major unit", () => {
    expect(plain(formatPrice("en", 8800, "EUR"))).toBe("€88.00");
    expect(plain(formatPrice("it", 1234567, "EUR"))).toBe("12.345,67 €");
  });

  it("knows currencies without minor units", () => {
    expect(formatPrice("en", 12000, "JPY")).toBe("¥12,000");
  });
});

describe("dates", () => {
  const start = new Date(2027, 0, 28);
  const end = new Date(2027, 1, 4);

  it("formats a date in the locale", () => {
    expect(formatDate("en", start)).toBe("Jan 28, 2027");
    expect(formatDate("it", start)).toBe("28 gen 2027");
  });

  it("formats a range without repeating the shared parts", () => {
    expect(plain(formatDateRange("en", start, end))).toBe(
      "Jan 28 – Feb 4, 2027",
    );
  });
});

describe("formatRelativeTime", () => {
  const now = new Date("2026-12-21T12:00:00Z");
  const at = (seconds: number) => new Date(now.getTime() + seconds * 1000);

  it("picks the largest unit that fits", () => {
    expect(formatRelativeTime("en", at(-5 * 3600), now)).toBe("5 hours ago");
    expect(formatRelativeTime("en", at(2 * 86400), now)).toBe("in 2 days");
    expect(formatRelativeTime("en", at(-30), now)).toBe("30 seconds ago");
  });

  it("uses words where the locale has them", () => {
    expect(formatRelativeTime("en", at(-86400), now)).toBe("yesterday");
    expect(formatRelativeTime("it", at(86400), now)).toBe("domani");
  });
});

describe("lists and plurals", () => {
  it("joins lists in the locale", () => {
    expect(formatList("en", ["MXP", "LIN", "BGY"])).toBe("MXP, LIN, and BGY");
    expect(formatList("it", ["MXP", "LIN", "BGY"])).toBe("MXP, LIN e BGY");
  });

  it("selects the plural category", () => {
    expect(pluralCategory("en", 1)).toBe("one");
    expect(pluralCategory("it", 3)).toBe("other");
  });
});

describe("distances and countries", () => {
  it("formats kilometres in whole units", () => {
    expect(plain(formatDistance("en", 1234.4))).toBe("1,234 km");
    expect(plain(formatDistance("it", 6.6))).toBe("7 km");
  });

  it("names a country in the active language", () => {
    expect(formatRegion("en", "IT")).toBe("Italy");
    expect(formatRegion("it", "PT")).toBe("Portogallo");
  });
});
