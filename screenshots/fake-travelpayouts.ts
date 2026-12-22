// A stand-in for the Travelpayouts API, so the screenshot job shows prices
// without the real API or a real token. Served by fake-sources.ts; the
// server reaches it through TRAVELPAYOUTS_BASE_URL. Answers are made up but
// the same question always gets the same answer, with local wall times and
// their offsets as the real API sends them:
// - `grouped_prices` (trips): the real sample's flights
//   (fixtures/grouped-prices.json) moved to the asked route and days.
// - `prices_for_dates` without a destination (Explore): a few fares to each
//   destination of a real answer (fixtures/explore-destinations.json) from
//   the asked airport, in the asked month. From Rome Fiumicino it fails,
//   for the picture of Explore when the source does not answer; from
//   Ciampino it asks to wait an hour (429 with Retry-After), for the
//   picture of Explore while the source is held.
import type { IncomingHttpHeaders } from "node:http";
import type { Reply } from "./fake-sources.ts";
import explore from "./fixtures/explore-destinations.json" with { type: "json" };
import sample from "./fixtures/grouped-prices.json" with { type: "json" };

// Airports of the shots; any other is taken to be on UTC.
const ZONES: Record<string, string> = {
  BGY: "Europe/Rome",
  LIN: "Europe/Rome",
  MXP: "Europe/Rome",
  FNC: "Atlantic/Madeira",
};
const FLIGHTS = Object.values(sample.data);

/** FNV-1a: a number from text, the same every run. */
export function hash(text: string) {
  let value = 0x811c9dc5;
  for (const char of text) {
    value = Math.imul(value ^ char.charCodeAt(0), 0x01000193) >>> 0;
  }
  return value;
}

export const day = (date: Date) => date.toISOString().slice(0, 10);
const ddmm = (date: Date) => day(date).slice(8, 10) + day(date).slice(5, 7);

/** `2027-02-04T19:05:00+01:00`: the wall time `HH:MM` of `date` in `airport`'s zone. */
function wallTime(airport: string, date: Date, time: string) {
  const name = new Intl.DateTimeFormat("en", {
    timeZone: ZONES[airport] ?? "UTC",
    timeZoneName: "longOffset",
  })
    .formatToParts(date)
    .find((part) => part.type === "timeZoneName")?.value;
  const offset = name?.slice(3) || "Z";
  return `${day(date)}T${time}:00${offset}`;
}

/** The cheapest round trip leaving on `date`, or none: like the real cache, not every day has one. */
function entry(
  origin: string,
  destination: string,
  date: Date,
  stays: [number, number],
) {
  const seed = hash(`${origin}${destination}${day(date)}`);
  if (seed % 10 < 4) return null;
  const flight = FLIGHTS[(seed >>> 4) % FLIGHTS.length];
  if (!flight) return null;
  const stay = stays[0] + ((seed >>> 8) % (stays[1] - stays[0] + 1));
  const back = new Date(date.getTime() + stay * 86_400_000);
  // 75% to 125% of the sample's price, a little more at weekends.
  const weekend = [0, 5, 6].includes(date.getUTCDay()) ? 1.12 : 1;
  const share = 0.75 + ((seed >>> 12) % 51) / 100;
  return {
    ...flight,
    origin,
    destination,
    origin_airport: origin,
    destination_airport: destination,
    departure_at: wallTime(origin, date, flight.departure_at.slice(11, 16)),
    return_at: wallTime(destination, back, flight.return_at.slice(11, 16)),
    price: Math.round(flight.price * share * weekend),
    link: `/search/${origin}${ddmm(date)}${destination}${ddmm(back)}1`,
  };
}

/** Every departure day of `month` (`2027-02`) that has a price. */
function answer(params: URLSearchParams) {
  const [origin, destination, month] = ["origin", "destination", "departure_at"]
    .map((name) => params.get(name) ?? "")
    .map((value) => value.toUpperCase());
  const stays: [number, number] = [
    Number(params.get("min_trip_duration")),
    Number(params.get("max_trip_duration")),
  ];
  const first = new Date(`${month}-01T00:00:00Z`);
  if (!origin || !destination || Number.isNaN(first.getTime())) return null;
  if (!(stays[0] >= 1 && stays[1] >= stays[0])) return null;
  const data: Record<string, unknown> = {};
  const date = new Date(first);
  while (date.getUTCMonth() === first.getUTCMonth()) {
    const found = entry(origin, destination, date, stays);
    if (found) data[day(date)] = found;
    date.setUTCDate(date.getUTCDate() + 1);
  }
  return { success: true, currency: params.get("currency"), data };
}

type Destination = [
  code: string,
  price: number,
  airline: string,
  flight: string,
  stopsOut: number,
  stopsBack: number,
  minutesOut: number,
  minutesBack: number,
  leaves: string,
  returns: string,
];
const DESTINATIONS = explore.destinations as Destination[];
// Linate a little dearer, Bergamo cheaper.
const AIRPORT_SHARE: Record<string, number> = { LIN: 1.15, BGY: 0.95 };
// The other fares to a destination fly other carriers, so blocking one
// airline does not take the destination away.
const OTHER_AIRLINES = ["FR", "VY", "AZ", "W4", "TP"];

/** A fare from `origin` to `destination`, leaving in `month`; none when that airport does not fly there. */
function fare(origin: string, month: string, row: Destination, index: number) {
  const [destination, price, airline, flight, stopsOut, stopsBack] = row;
  const [, , , , , , minutesOut, minutesBack, leaves, returns] = row;
  if (hash(`${origin}${destination}`) % 6 === 0) return null;
  const seed = hash(`${origin}${destination}${month}${index}`);
  const date = new Date(`${month}-01T00:00:00Z`);
  date.setUTCDate(1 + (seed % 28));
  const back = new Date(date.getTime() + (2 + ((seed >>> 5) % 9)) * 86_400_000);
  // 85% to 135% of the real price.
  const share = 0.85 + ((seed >>> 9) % 51) / 100;
  const airport = AIRPORT_SHARE[origin] ?? 1;
  return {
    origin,
    destination,
    origin_airport: origin,
    destination_airport: destination,
    departure_at: wallTime(origin, date, leaves),
    return_at: wallTime(destination, back, returns),
    airline: index === 0 ? airline : OTHER_AIRLINES[seed % 5],
    flight_number: flight,
    price: Math.round(price * share * airport),
    transfers: stopsOut,
    return_transfers: stopsBack,
    duration: minutesOut + minutesBack,
    duration_to: minutesOut,
    duration_back: minutesBack,
    gate: "Tickets",
    link: `/search/${origin}${ddmm(date)}${destination}${ddmm(back)}1`,
  };
}

/** Three fares a destination from `origin` in `departure_at` (a month), cheapest first. */
function anywhere(params: URLSearchParams) {
  const origin = (params.get("origin") ?? "").toUpperCase();
  const month = params.get("departure_at") ?? "";
  if (!/^[A-Z]{3}$/.test(origin) || !/^\d{4}-\d{2}$/.test(month)) return null;
  const direct = params.get("direct") === "true";
  const data = DESTINATIONS.flatMap((row) =>
    [0, 1, 2].map((index) => fare(origin, month, row, index)),
  )
    .filter((entry) => entry !== null)
    .filter(
      (entry) => !direct || entry.transfers + entry.return_transfers === 0,
    )
    .sort((a, b) => a.price - b.price);
  return { success: true, currency: params.get("currency"), data };
}

// Fiumicino fails; Ciampino asks to wait an hour, which holds the source
// for every later search and check (the capture's last stage).
const FAILING = "FCO";
const WAIT = "CIA";

const ANSWERS: Record<string, (params: URLSearchParams) => unknown> = {
  "/aviasales/v3/grouped_prices": answer,
  "/aviasales/v3/prices_for_dates": anywhere,
};

/** The answer to `GET /aviasales/v3/grouped_prices` or `prices_for_dates`. */
export function travelpayouts(url: URL, headers: IncomingHttpHeaders): Reply {
  if (!headers["x-access-token"]) return [401, { success: false }];
  const reply = ANSWERS[url.pathname];
  if (!reply) return [404, { success: false }];
  const origin = url.searchParams.get("origin");
  if (origin === FAILING) return [500, {}];
  if (origin === WAIT) return [429, {}, { "retry-after": "3600" }];
  const body = reply(url.searchParams);
  return body ? [200, body] : [400, { success: false }];
}
