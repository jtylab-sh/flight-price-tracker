import type { Airport, AirportSize } from "./airports";

export interface SearchEntry {
  airport: Airport;
  /** Airport and served city codes, lower case. */
  codes: string[];
  /** Served city names (English and Italian), normalized. */
  cities: string[];
  cityWords: string[];
  /** Name, cities and the source's search keywords. */
  allWords: string[];
}

const SIZE_ORDER: Record<AirportSize, number> = {
  large: 0,
  medium: 1,
  small: 2,
};

/** Lower case without accents: "São Paulo" and "sao paulo" compare equal. */
export function normalize(text: string): string {
  return text.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();
}

function words(text: string): string[] {
  return normalize(text)
    .split(/[^\p{L}\p{N}]+/u)
    .filter(Boolean);
}

export function createSearchIndex(
  entries: readonly { airport: Airport; keywords: string }[],
): SearchEntry[] {
  return entries.map(({ airport, keywords }) => {
    const cities = [airport.city, airport.cityIt].filter(Boolean);
    return {
      airport,
      codes: [airport.code, airport.cityCode].map((c) => c.toLowerCase()),
      cities: cities.map((city) => words(city).join(" ")),
      cityWords: cities.flatMap(words),
      allWords: words(`${airport.name} ${cities.join(" ")} ${keywords}`),
    };
  });
}

const allExact = (typed: string[], candidates: string[]) =>
  typed.every((word) => candidates.includes(word));

const allPrefix = (typed: string[], candidates: string[]) =>
  typed.every((word) => candidates.some((other) => other.startsWith(word)));

/** Lower is better; undefined means no match. */
function rank(entry: SearchEntry, query: string, typed: string[]) {
  if (entry.codes.includes(query)) return 0;
  if (entry.cities.includes(query)) return 1;
  // One letter is the start of a word, not a whole one: "m" is not the
  // initial in "James M. Cox".
  if (query.length > 1 && allExact(typed, entry.allWords)) return 2;
  // Short input is often both a code and the start of a city: "ro" offers
  // ROB and Rome together, ordered by size.
  if (entry.codes[0]?.startsWith(query) || allPrefix(typed, entry.cityWords))
    return 3;
  if (allPrefix(typed, entry.allWords)) return 4;
  return undefined;
}

/**
 * Airports for what the user typed: an airport or city code, then a whole
 * city name ("london" before East London), then whole words anywhere (not
 * for a single letter), then code or city prefixes ("bari" lists Bari before
 * Bariloche), then word prefixes anywhere. Bigger airports first within each
 * group.
 */
export function searchAirports(
  index: readonly SearchEntry[],
  query: string,
  limit = 8,
): Airport[] {
  const typed = words(query);
  if (typed.length === 0) return [];
  const compact = typed.join(" ");
  const hits: { airport: Airport; score: number }[] = [];
  for (const entry of index) {
    const score = rank(entry, compact, typed);
    if (score !== undefined) hits.push({ airport: entry.airport, score });
  }
  return hits
    .sort(
      (a, b) =>
        a.score - b.score ||
        SIZE_ORDER[a.airport.size] - SIZE_ORDER[b.airport.size] ||
        a.airport.code.localeCompare(b.airport.code),
    )
    .slice(0, limit)
    .map(({ airport }) => airport);
}
