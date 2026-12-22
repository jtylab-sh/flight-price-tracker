// The demo trips: what `seed.ts` adds to a fresh server. The screenshots add
// the Madeira trip, the one-way and the open jaw through the web app. Edit
// freely; never put an address, a token or a password here.
import type { components } from "../web/src/api/schema.d.ts";

type NewTrip = components["schemas"]["NewTrip"];

/**
 * When the script started. The screenshots also fix the page's clock here,
 * so the trips' dates are counted from the same moment.
 */
export const NOW = new Date();

/** The UTC day `days` after `NOW`, as YYYY-MM-DD. */
function ahead(days: number) {
  return new Date(NOW.getTime() + days * 86_400_000).toISOString().slice(0, 10);
}

/** The README's example, filters included: a six week window, three weeks out. */
export const MADEIRA = {
  name: "Madeira",
  origins: ["MXP", "LIN", "BGY"],
  destinations: ["FNC"],
  earliestDeparture: ahead(21),
  latestReturn: ahead(63),
  minStayDays: 5,
  maxStayDays: 7,
  maxStops: 1,
  maxTravelMinutes: 8 * 60,
  departureWeekdays: ["tuesday", "thursday", "friday"],
  passengers: 2,
} satisfies NewTrip;

/** A one-way in a month, over two weeks: 26 EUR from Bergamo in December 2026. */
export const LISBON = {
  name: "Lisbon, one way",
  tripType: "one_way",
  origins: ["MXP", "LIN", "BGY"],
  destinations: ["LIS"],
  earliestDeparture: ahead(28),
  latestReturn: ahead(42),
} satisfies NewTrip;

/**
 * Out to Lisbon, back from Porto to Milan, in a month for 4 to 7 days,
 * checked against the real Travelpayouts in December 2026: 53 EUR as two
 * tickets (Bergamo to Lisbon 26 EUR, Porto to Bergamo 27 EUR).
 */
export const LISBON_PORTO = {
  name: "Lisbon and Porto",
  tripType: "open_jaw",
  origins: ["MXP", "LIN", "BGY"],
  destinations: ["LIS"],
  returnOrigins: ["OPO"],
  earliestDeparture: ahead(28),
  latestReturn: ahead(56),
  minStayDays: 4,
  maxStayDays: 7,
} satisfies NewTrip;

/**
 * For the screenshots only, not seeded: out to Tokyo, back from Osaka.
 * The real Travelpayouts had no fare back from Osaka in December 2026, so
 * the trip finds only its way out.
 */
export const TOKYO_OSAKA = {
  name: "Tokyo and Osaka",
  tripType: "open_jaw",
  origins: ["MXP", "LIN", "BGY"],
  destinations: ["NRT", "HND"],
  returnOrigins: ["KIX"],
  earliestDeparture: ahead(28),
  latestReturn: ahead(56),
  minStayDays: 7,
  maxStayDays: 14,
} satisfies NewTrip;

/** Trips the seed adds when the account has none of the same name. */
export const TRIPS: NewTrip[] = [
  MADEIRA,
  LISBON,
  LISBON_PORTO,
  {
    name: "Copenhagen",
    origins: ["MXP", "BGY"],
    destinations: ["CPH"],
    earliestDeparture: ahead(60),
    latestReturn: ahead(120),
    minStayDays: 2,
    maxStayDays: 4,
  },
];
