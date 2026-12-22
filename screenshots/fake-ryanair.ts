// A stand-in for Ryanair's fare finder (`cheapestPerDay`), in the shape of
// the real answers in server/tests/fixtures/ryanair/: every day of the
// month, a fare or `unavailable`. Like the real one in the captures, it
// flies Malpensa and Madeira both ways on Tuesdays and Thursdays only, and
// no other route of the shots (Bergamo and Linate answer every day
// unavailable).
import type { IncomingHttpHeaders } from "node:http";
import type { Reply } from "./fake-sources.ts";
import { day } from "./fake-travelpayouts.ts";

const FLOWN = new Set(["MXP/FNC", "FNC/MXP"]);
const FARE_WEEKDAYS = [2, 4];
/** Departure and arrival wall times, as in the captures. */
const TIMES: Record<string, [string, string]> = {
  MXP: ["17:45", "20:55"],
  FNC: ["12:40", "17:20"],
};

/**
 * The one cheap outbound day: the first Tuesday or Thursday four weeks or
 * more after today. The trip of the shots leaves between three weeks and
 * nine weeks after the run, so it always has this day.
 */
export function cheapDay(today = new Date()) {
  const date = new Date(today);
  date.setUTCDate(date.getUTCDate() + 28);
  while (!FARE_WEEKDAYS.includes(date.getUTCDay())) {
    date.setUTCDate(date.getUTCDate() + 1);
  }
  return day(date);
}

/** Euros of the fare from `from` on `date`: one cheap day, a flat return. */
function fare(from: string, date: Date) {
  if (from === "FNC") return 49.99;
  if (day(date) === cheapDay()) return 54.99;
  return 84.99 + (date.getUTCDate() % 3) * 10;
}

function entry(from: string, flown: boolean, date: Date, currency: string) {
  const [leaves, lands] = TIMES[from] ?? ["12:00", "15:00"];
  if (!flown || !FARE_WEEKDAYS.includes(date.getUTCDay())) {
    const none = { arrivalDate: null, departureDate: null, price: null };
    return { day: day(date), ...none, soldOut: false, unavailable: true };
  }
  const value = fare(from, date);
  const [main, fraction] = value.toFixed(2).split(".");
  return {
    day: day(date),
    arrivalDate: `${day(date)}T${lands}:00`,
    departureDate: `${day(date)}T${leaves}:00`,
    price: {
      value,
      valueMainUnit: main,
      valueFractionalUnit: fraction,
      currencyCode: currency,
      currencySymbol: currency === "EUR" ? "€" : currency,
    },
    soldOut: false,
    unavailable: false,
  };
}

/** The answer to `GET /farfnd/v4/oneWayFares/<from>/<to>/cheapestPerDay`. */
export function ryanair(url: URL, _headers: IncomingHttpHeaders): Reply {
  const route = /^\/farfnd\/v4\/oneWayFares\/(\w{3})\/(\w{3})\/cheapestPerDay$/;
  const match = route.exec(url.pathname);
  const month = url.searchParams.get("outboundMonthOfDate") ?? "";
  const first = new Date(`${month}T00:00:00Z`);
  if (!match || Number.isNaN(first.getTime())) return [404, {}];
  const [, from = "", to = ""] = match;
  const currency = url.searchParams.get("currency") ?? "EUR";
  const fares = [];
  const date = new Date(first);
  while (date.getUTCMonth() === first.getUTCMonth()) {
    fares.push(entry(from, FLOWN.has(`${from}/${to}`), date, currency));
    date.setUTCDate(date.getUTCDate() + 1);
  }
  const priced = fares
    .filter((fare) => fare.price)
    .sort((a, b) => (a.price?.value ?? 0) - (b.price?.value ?? 0));
  const outbound = {
    fares,
    maxFare: priced.at(-1) ?? null,
    minFare: priced[0] ?? null,
  };
  return [200, { outbound }];
}
