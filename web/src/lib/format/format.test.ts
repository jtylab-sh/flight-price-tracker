import { describe, expect, it } from "vitest";
import {
  capitalize,
  formatDate,
  formatDateRange,
  formatDistance,
  formatDuration,
  formatTime,
  formatList,
  formatPrice,
  formatRegion,
  formatWeekday,
  minorPerMajor,
  formatRelativeTime,
  pluralCategory,
} from ".";

// Intl puts no-break spaces in some formats; compare with plain spaces.
const plain = (text: string) => text.replace(/\s/gu, " ");

describe("formatPrice", () => {
  it("turns minor units into the currency's major unit", () => {
    expect(plain(formatPrice("en", 8850, "EUR"))).toBe("€88.50");
    expect(plain(formatPrice("it", 1234567, "EUR"))).toBe("12.345,67 €");
  });

  it("drops the decimals of whole amounts", () => {
    expect(plain(formatPrice("en", 8800, "EUR"))).toBe("€88");
    expect(plain(formatPrice("it", 8800, "EUR"))).toBe("88 €");
  });

  it("knows currencies without minor units", () => {
    expect(formatPrice("en", 12000, "JPY")).toBe("¥12,000");
    expect(plain(formatPrice("it", 12000, "JPY"))).toBe("12.000 JPY");
  });

  it("reads minor units as the server stores them, not as Intl counts them", () => {
    // Intl gives HUF no decimals; the server keeps two.
    expect(plain(formatPrice("en", 4500000, "HUF"))).toBe("HUF 45,000");
    expect(minorPerMajor("HUF")).toBe(100);
    expect(minorPerMajor("KRW")).toBe(1);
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
  const now = Date.parse("2026-12-21T12:00:00Z");
  const at = (seconds: number) => new Date(now + seconds * 1000);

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

describe("formatDuration", () => {
  it("leaves out the parts that are zero", () => {
    expect(plain(formatDuration("en", 155))).toBe("2 hr, 35 min");
    expect(plain(formatDuration("it", 155))).toBe("2 h e 35 min");
    expect(plain(formatDuration("en", 360, "long"))).toBe("6 hours");
    expect(plain(formatDuration("en", 1440, "long"))).toBe("1 day");
    expect(plain(formatDuration("it", 45, "long"))).toBe("45 minuti");
  });

  it("says zero minutes rather than nothing", () => {
    expect(plain(formatDuration("en", 0))).toBe("0 min");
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

describe("weekdays", () => {
  it("names a day from Monday as 0", () => {
    expect(formatWeekday("en", 4)).toBe("Fri");
    expect(formatWeekday("it", 6, "long")).toBe("domenica");
  });

  it("starts a phrase with a capital letter", () => {
    expect(capitalize("it", "solo voli diretti")).toBe("Solo voli diretti");
  });
});

describe("formatTime", () => {
  it("writes the time of an instant as the locale does, in a time zone", () => {
    const at = new Date("2027-01-04T07:00:00Z");
    expect(plain(formatTime("en", at, "UTC"))).toBe("7:00 AM");
    expect(plain(formatTime("en", at, "America/New_York"))).toBe("2:00 AM");
    expect(formatTime("it", at, "Europe/Rome")).toBe("8:00");
  });
});
