// A stand-in for the model that reads "Describe your trip", in the shape of
// Anthropic's Messages API. The server reaches it through DESCRIBE_BASE_URL.
// It knows the texts below and works their dates out from the day it was
// told, so a server that does not send the day fails. Any other text has no
// trip in it.
import type { IncomingHttpHeaders } from "node:http";
import type { Reply } from "./fake-sources.ts";

interface Place {
  name: string;
  country: string | null;
}

const NOTHING = {
  tripType: null as string | null,
  origins: [] as Place[],
  destinations: [] as Place[],
  returnOrigins: [] as Place[],
  returnDestinations: [] as Place[],
  earliestDeparture: null as string | null,
  latestReturn: null as string | null,
  minStayDays: null as number | null,
  maxStayDays: null as number | null,
  departureWeekdays: [] as string[],
  returnWeekdays: [] as string[],
  maxStops: null as number | null,
  maxTravelMinutes: null as number | null,
  passengers: null as number | null,
};

/** The first `monthDay` (`MM-DD`) on or after `day` (`YYYY-MM-DD`). */
function next(monthDay: string, day: string) {
  const year = Number(day.slice(0, 4));
  const date = `${year}-${monthDay}`;
  return date >= day ? date : `${year + 1}-${monthDay}`;
}

const MILAN = { name: "Milan", country: "IT" };

export const EXAMPLE =
  "Five to seven days in Madeira from Milan, between January 12 and February 23, leaving on a Tuesday, Thursday or Friday. Two of us, no more than 8 hours each way.";

/** No stay, and a place without an airport. */
export const UNCLEAR = "Da Milano ad Atlantide, tra il 10 marzo e il 2 aprile.";

/** What the model reads in each text it knows, on the day `today`. */
const TEXTS: Record<string, (today: string) => Partial<typeof NOTHING>> = {
  [EXAMPLE]: (today) => {
    const earliestDeparture = next("01-12", today);
    return {
      tripType: "round_trip",
      origins: [MILAN],
      destinations: [{ name: "Madeira", country: "PT" }],
      earliestDeparture,
      latestReturn: next("02-23", earliestDeparture),
      minStayDays: 5,
      maxStayDays: 7,
      departureWeekdays: ["tuesday", "thursday", "friday"],
      maxTravelMinutes: 480,
      passengers: 2,
    };
  },
  [UNCLEAR]: (today) => {
    const earliestDeparture = next("03-10", today);
    return {
      tripType: "round_trip",
      origins: [MILAN],
      destinations: [{ name: "Atlantis", country: null }],
      earliestDeparture,
      latestReturn: next("04-02", earliestDeparture),
    };
  },
};

/** The text at which it fails, as an overloaded model does. */
export const FAILS = "Fail, please.";

/** The answer to `POST /v1/messages`. */
export function model(
  url: URL,
  headers: IncomingHttpHeaders,
  body: string,
): Reply {
  const error = (status: number, type: string): Reply => [
    status,
    { type: "error", error: { type, message: "made up" } },
  ];
  if (url.pathname !== "/v1/messages") return error(404, "not_found_error");
  if (!headers.authorization) return error(401, "authentication_error");
  const { system, messages } = JSON.parse(body) as {
    system: string;
    messages: { content: string }[];
  };
  const today = /Today is \w+, (\d{4}-\d\d-\d\d)/.exec(system)?.[1];
  const text = messages[0]?.content;
  if (!today || !text) return error(400, "invalid_request_error");
  if (text === FAILS) return error(529, "overloaded_error");
  const trip = { ...NOTHING, ...TEXTS[text]?.(today) };
  return [
    200,
    {
      type: "message",
      role: "assistant",
      content: [{ type: "text", text: JSON.stringify(trip) }],
      stop_reason: "end_turn",
      usage: { input_tokens: 1800, output_tokens: 400 },
    },
  ];
}
