// A stand-in for the Travelpayouts `grouped_prices` API, so the screenshot
// job shows prices without the real API or a real token. Started by the
// `screenshots` workflow; the server reaches it through
// TRAVELPAYOUTS_BASE_URL. Answers are made up but the same question always
// gets the same answer: entries are the real sample's flights
// (fixtures/grouped-prices.json) moved to the asked route and days, with
// local wall times and their offsets as the real API sends them.
import { createServer } from "node:http";
import sample from "./fixtures/grouped-prices.json" with { type: "json" };

const PORT = Number(process.env.FAKE_TRAVELPAYOUTS_PORT ?? 8099);
// Airports of the shots; any other is taken to be on UTC.
const ZONES: Record<string, string> = {
  BGY: "Europe/Rome",
  LIN: "Europe/Rome",
  MXP: "Europe/Rome",
  FNC: "Atlantic/Madeira",
};
const FLIGHTS = Object.values(sample.data);

/** FNV-1a: a number from text, the same every run. */
function hash(text: string) {
  let value = 0x811c9dc5;
  for (const char of text) {
    value = Math.imul(value ^ char.charCodeAt(0), 0x01000193) >>> 0;
  }
  return value;
}

const day = (date: Date) => date.toISOString().slice(0, 10);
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

createServer((request, response) => {
  const url = new URL(request.url ?? "/", "http://fake");
  const send = (status: number, body: unknown) => {
    response.writeHead(status, { "content-type": "application/json" });
    response.end(JSON.stringify(body));
  };
  if (!request.headers["x-access-token"]) return send(401, { success: false });
  if (url.pathname !== "/aviasales/v3/grouped_prices") {
    return send(404, { success: false });
  }
  const body = answer(url.searchParams);
  console.log(request.method, url.search, body ? "ok" : "refused");
  send(body ? 200 : 400, body ?? { success: false });
}).listen(PORT, () => {
  console.log(`fake Travelpayouts on port ${PORT}`);
});
