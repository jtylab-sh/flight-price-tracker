// A stand-in for SerpApi's Google Flights engine (round trips on one date
// pair), in the shape of server/tests/fixtures/serpapi/flights.json. It
// knows two itineraries to Madeira: Ryanair's direct flight from Malpensa
// and a TAP connection from Linate through Lisbon, which is the cheapest
// of the trip on the fake Ryanair's cheap day. The calendar engine is not
// faked: the server asks it only when the other sources found nothing.
// Prices are for everyone asked (`adults`), as Google Flights gives them.
import type { IncomingHttpHeaders } from "node:http";
import { cheapDay } from "./fake-ryanair.ts";
import type { Reply } from "./fake-sources.ts";

type Hop = [
  from: string,
  leaves: string,
  to: string,
  lands: string,
  flight: string,
];

interface Itinerary {
  hops: Hop[];
  airline: string;
  minutes: number;
  /** Euros per person for the round trip leaving on `date`. */
  price: (date: string) => number;
}

const ITINERARIES: Itinerary[] = [
  {
    hops: [["MXP", "06:25", "FNC", "09:10", "FR 6672"]],
    airline: "Ryanair",
    minutes: 225,
    price: () => 119,
  },
  {
    hops: [
      ["LIN", "06:00", "LIS", "07:50", "TP 827"],
      ["LIS", "09:30", "FNC", "11:15", "TP 1695"],
    ],
    airline: "TAP Air Portugal",
    minutes: 375,
    price: (date: string) => (date === cheapDay() ? 98 : 139),
  },
];

const airport = (id: string, date: string, time: string) => ({
  name: id,
  id,
  time: `${date} ${time}`,
});

/** The answer to `GET /search.json?engine=google_flights`. */
export function serpapi(url: URL, _headers: IncomingHttpHeaders): Reply {
  const params = url.searchParams;
  if (!params.get("api_key")) return [401, { error: "Invalid API key." }];
  const date = params.get("outbound_date") ?? "";
  const origins = (params.get("departure_id") ?? "").split(",");
  const destinations = (params.get("arrival_id") ?? "").split(",");
  const adults = Number(params.get("adults") ?? "1");
  const search_metadata = { id: "fake", status: "Success" };
  const engine = params.get("engine");
  if (url.pathname !== "/search.json" || engine !== "google_flights") {
    return [200, { search_metadata, error: "This engine is not faked." }];
  }
  const found = ITINERARIES.filter(({ hops }) => {
    const from = hops[0]?.[0] ?? "";
    const to = hops.at(-1)?.[2] ?? "";
    return origins.includes(from) && destinations.includes(to);
  }).map(({ hops, airline, minutes, price }) => ({
    flights: hops.map(([from, leaves, to, lands, flight_number]) => ({
      departure_airport: airport(from, date, leaves),
      arrival_airport: airport(to, date, lands),
      airline,
      flight_number,
    })),
    total_duration: minutes,
    price: price(date) * adults,
    type: "Round trip",
  }));
  if (found.length === 0) {
    const error = "Google Flights hasn't returned any results for this query.";
    return [200, { search_metadata, error }];
  }
  found.sort((a, b) => a.price - b.price);
  const [best, ...other] = found;
  const search_parameters = Object.fromEntries(params);
  delete search_parameters["api_key"];
  return [
    200,
    {
      search_metadata,
      search_parameters,
      best_flights: [best],
      other_flights: other,
    },
  ];
}
