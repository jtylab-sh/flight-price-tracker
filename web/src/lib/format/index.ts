/**
 * Formatting through Intl. Every function takes the locale first; components
 * get them bound to the active language from `useFormat()`.
 */

/** Formats a price kept as an integer in minor units (cents for EUR). */
export function formatPrice(
  locale: string,
  amountMinor: number,
  currency: string,
): string {
  const format = new Intl.NumberFormat(locale, { style: "currency", currency });
  const digits = format.resolvedOptions().maximumFractionDigits ?? 0;
  return format.format(amountMinor / 10 ** digits);
}

export function formatDate(
  locale: string,
  date: Date,
  options: Intl.DateTimeFormatOptions = { dateStyle: "medium" },
): string {
  return new Intl.DateTimeFormat(locale, options).format(date);
}

export function formatDateRange(
  locale: string,
  start: Date,
  end: Date,
  options: Intl.DateTimeFormatOptions = { dateStyle: "medium" },
): string {
  return new Intl.DateTimeFormat(locale, options).formatRange(start, end);
}

const UNITS: [Intl.RelativeTimeFormatUnit, number][] = [
  ["year", 365 * 24 * 3600],
  ["month", 30 * 24 * 3600],
  ["week", 7 * 24 * 3600],
  ["day", 24 * 3600],
  ["hour", 3600],
  ["minute", 60],
];

/** "5 hours ago", "in 2 days": the largest unit that fits, rounded. */
export function formatRelativeTime(
  locale: string,
  date: Date,
  now: Date = new Date(),
): string {
  const seconds = (date.getTime() - now.getTime()) / 1000;
  const format = new Intl.RelativeTimeFormat(locale, { numeric: "auto" });
  for (const [unit, size] of UNITS) {
    if (Math.abs(seconds) >= size)
      return format.format(Math.round(seconds / size), unit);
  }
  return format.format(Math.round(seconds), "second");
}

export function formatList(
  locale: string,
  items: readonly string[],
  type: Intl.ListFormatType = "conjunction",
): string {
  return new Intl.ListFormat(locale, { type }).format(items);
}

/** "7 km": a distance in whole kilometres, in the locale's unit style. */
export function formatDistance(locale: string, kilometres: number): string {
  return new Intl.NumberFormat(locale, {
    style: "unit",
    unit: "kilometer",
    maximumFractionDigits: 0,
  }).format(kilometres);
}

/** Country or region name from its ISO 3166 code ("IT" is "Italy" or "Italia"). */
export function formatRegion(locale: string, code: string): string {
  return new Intl.DisplayNames(locale, { type: "region" }).of(code) ?? code;
}

/** Plural category of a count, for picking a form outside message catalogs. */
export function pluralCategory(
  locale: string,
  count: number,
): Intl.LDMLPluralRule {
  return new Intl.PluralRules(locale).select(count);
}
