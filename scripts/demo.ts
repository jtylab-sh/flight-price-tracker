// The demo trips: what `seed.ts` adds to a fresh server. The screenshots add
// the Madeira trip through the web app. Edit freely; never put an address, a
// token or a password here.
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

/** Trips the seed adds when the account has none of the same name. */
export const TRIPS: NewTrip[] = [
  MADEIRA,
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
