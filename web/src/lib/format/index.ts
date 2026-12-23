/**
 * Formatting through Intl. Every function takes the locale first; components
 * get them bound to the active language from `useFormat()`.
 */

const made = new Map<string, unknown>();

/**
 * The formatter for a locale and options, made once: making one costs far
 * more than using it. A date formatter stays in the time zone it was made in,
 * so a device that changes zone gets new ones.
 */
function kept<Options, Formatter>(
  Kind: new (locale: string, options: Options) => Formatter,
  locale: string,
  options: Options,
): Formatter {
  const zone = new Date().getTimezoneOffset();
  const key = [Kind.name, locale, zone, JSON.stringify(options)].join();
  const formatter = (made.get(key) as Formatter) ?? new Kind(locale, options);
  made.set(key, formatter);
  return formatter;
}

/**
 * Formats a price kept as an integer in minor units (cents for EUR). Whole
 * amounts drop their zero decimals: €88, but €88.50.
 */
export function formatPrice(
  locale: string,
  amountMinor: number,
  currency: string,
): string {
  return kept(Intl.NumberFormat, locale, {
    style: "currency",
    currency,
    trailingZeroDisplay: "stripIfInteger",
  }).format(amountMinor / minorPerMajor(currency));
}

/**
 * Minor units in one major unit, as the server stores prices: 1 for yen and
 * won, 100 for every other currency (`Currency::minor_digits` in
 * server/src/money.rs). Not `Intl`'s digits, which say 0 for HUF.
 */
export function minorPerMajor(currency: string): number {
  return ["JPY", "KRW"].includes(currency.toUpperCase()) ? 1 : 100;
}

export function formatDate(
  locale: string,
  date: Date,
  options: Intl.DateTimeFormatOptions = { dateStyle: "medium" },
): string {
  return kept(Intl.DateTimeFormat, locale, options).format(date);
}

export function formatDateRange(
  locale: string,
  start: Date,
  end: Date,
  options: Intl.DateTimeFormatOptions = { dateStyle: "medium" },
): string {
  return kept(Intl.DateTimeFormat, locale, options).formatRange(start, end);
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
  now: number,
): string {
  const seconds = (date.getTime() - now) / 1000;
  const format = kept(Intl.RelativeTimeFormat, locale, { numeric: "auto" });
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
  return kept(Intl.ListFormat, locale, { type }).format(items);
}

const DURATION_UNITS: [Intl.RelativeTimeFormatUnit, number][] = [
  ["day", 24 * 60],
  ["hour", 60],
  ["minute", 1],
];

/**
 * A length of time given in minutes, in days, hours and minutes, leaving out
 * the zero parts: "2 hr 35 min", or "6 hours" with the long unit display.
 */
export function formatDuration(
  locale: string,
  minutes: number,
  unitDisplay: "long" | "short" | "narrow" = "short",
): string {
  let rest = Math.max(0, Math.round(minutes));
  const parts: string[] = [];
  for (const [unit, size] of DURATION_UNITS) {
    const count = Math.floor(rest / size);
    rest -= count * size;
    if (count > 0 || (unit === "minute" && parts.length === 0))
      parts.push(
        kept(Intl.NumberFormat, locale, {
          style: "unit",
          unit,
          unitDisplay,
        }).format(count),
      );
  }
  return kept(Intl.ListFormat, locale, {
    type: "unit",
    style: unitDisplay,
  }).format(parts);
}

/** "7 km": a distance in whole kilometres, in the locale's unit style. */
export function formatDistance(locale: string, kilometres: number): string {
  return kept(Intl.NumberFormat, locale, {
    style: "unit",
    unit: "kilometer",
    maximumFractionDigits: 0,
  }).format(kilometres);
}

/** Country or region name from its ISO 3166 code ("IT" is "Italy" or "Italia"). */
export function formatRegion(locale: string, code: string): string {
  return kept(Intl.DisplayNames, locale, { type: "region" }).of(code) ?? code;
}

/** Plural category of a count, for picking a form outside message catalogs. */
export function pluralCategory(
  locale: string,
  count: number,
): Intl.LDMLPluralRule {
  return new Intl.PluralRules(locale).select(count);
}

/**
 * A day of the week, "Fri" or "Friday" ("ven", "venerdì"), from its index
 * with Monday as 0.
 */
export function formatWeekday(
  locale: string,
  index: number,
  weekday: "long" | "short" = "short",
): string {
  // 1 January 2024 was a Monday.
  const day = new Date(Date.UTC(2024, 0, 1 + index));
  return kept(Intl.DateTimeFormat, locale, { weekday, timeZone: "UTC" }).format(
    day,
  );
}

/** The time of day of an instant, "8:00 AM" or "8:00", in the reader's time zone by default. */
export function formatTime(
  locale: string,
  at: Date,
  timeZone?: string,
): string {
  return kept(Intl.DateTimeFormat, locale, {
    hour: "numeric",
    minute: "2-digit",
    timeZone,
  }).format(at);
}

/** The text with its first letter upper case, as the locale writes it. */
export function capitalize(locale: string, text: string): string {
  return text.charAt(0).toLocaleUpperCase(locale) + text.slice(1);
}
