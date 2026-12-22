/**
 * Calendar days as ISO strings ("2027-01-28"), the form the API uses. They
 * carry no time zone, so they are read as local days, never as UTC instants.
 */

const MS_PER_DAY = 24 * 3600 * 1000;

function parts(day: string): [number, number, number] {
  const [year = NaN, month = NaN, date = NaN] = day.split("-").map(Number);
  return [year, month, date];
}

/** The local midnight of a day, for formatting it with `Intl`. */
export function dayToDate(day: string): Date {
  const [year, month, date] = parts(day);
  return new Date(year, month - 1, date);
}

/** The local day of an instant, as an ISO string. */
export function dateToDay(date: Date): string {
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${String(date.getFullYear())}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}`;
}

/** The UTC day of an instant in milliseconds, as the server counts days. */
export function utcDay(ms: number): string {
  return new Date(ms).toISOString().slice(0, 10);
}

/** Whole days from one day to another: 2027-01-28 to 2027-02-04 is 7. */
export function daysBetween(from: string, to: string): number {
  const [y1, m1, d1] = parts(from);
  const [y2, m2, d2] = parts(to);
  return Math.round(
    (Date.UTC(y2, m2 - 1, d2) - Date.UTC(y1, m1 - 1, d1)) / MS_PER_DAY,
  );
}

/** The day `days` after `day` (before, when negative). */
export function addDays(day: string, days: number): string {
  const [year, month, date] = parts(day);
  const moved = new Date(Date.UTC(year, month - 1, date + days));
  return moved.toISOString().slice(0, 10);
}
