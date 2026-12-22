import type { Schemas } from "../../api";
import type { PriceOption } from "./trips";

/** One way of an option, as the trip page shows it. */
export interface Leg {
  from: string;
  to: string;
  stops: number | null;
  minutes: number | null;
  /** The airline's name, else its code; null when the source names none. */
  airline: string | null;
}

/**
 * An option's ways: out, and back unless it is a one-way. The way back
 * leaves from its own airport (an open jaw's) and names its own airline
 * when the source does (a way back from a one-way fare).
 */
export function optionLegs(option: PriceOption): {
  out: Leg;
  back: Leg | null;
} {
  const out = {
    from: option.origin,
    to: option.destination,
    stops: option.stopsOut,
    minutes: option.durationOutMinutes,
    airline: option.airlineName ?? option.airline,
  };
  if (option.returnDate === null) return { out, back: null };
  const back = {
    from: option.returnOrigin ?? option.destination,
    to: option.returnDestination ?? option.origin,
    stops: option.stopsBack,
    minutes: option.durationBackMinutes,
    airline: option.returnAirlineName ?? option.returnAirline,
  };
  return { out, back };
}

interface Ticket {
  price: Schemas["Money"];
  bookingUrl: string | null;
}

/**
 * The two tickets of an option made of separate ones (an open jaw from
 * one-way fares), each with its share of the price and its own link; null
 * when one ticket covers the trip.
 */
export function tickets(
  option: PriceOption,
): { out: Ticket; back: Ticket } | null {
  const back = option.returnTicket;
  if (!back) return null;
  const { amount, currency } = option.price;
  return {
    out: {
      price: { amount: amount - back.price.amount, currency },
      bookingUrl: option.bookingUrl,
    },
    back,
  };
}

/** Stops on a way of an option: on both ways, or on one of them. */
export interface WayStops {
  way: "both" | "out" | "back";
  stops: number;
}

/**
 * An option's stops as a row says them: once when both ways have as many
 * (or it is a one-way), else each way's, leaving out a way the source
 * gives no count for.
 */
export function wayStops({ out, back }: ReturnType<typeof optionLegs>) {
  const ways: (WayStops | null)[] =
    back === null || back.stops === out.stops
      ? [out.stops === null ? null : { way: "both", stops: out.stops }]
      : [
          out.stops === null ? null : { way: "out", stops: out.stops },
          back.stops === null ? null : { way: "back", stops: back.stops },
        ];
  return ways.filter((way) => way !== null);
}
