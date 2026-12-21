import { createSearchIndex, type SearchEntry } from "./search";

export type AirportSize = "large" | "medium" | "small";

export interface Airport {
  /** IATA code, upper case. */
  code: string;
  name: string;
  /** The city it serves, in English (Milan for Malpensa, not Ferno). */
  city: string;
  /** Its Italian name, empty when the same as `city`. */
  cityIt: string;
  /** IATA code of that city (MIL), the airport's own code if it serves its own. */
  cityCode: string;
  /** ISO 3166-1 alpha-2; show it with `useFormat().region`. */
  country: string;
  latitude: number;
  longitude: number;
  size: AirportSize;
}

export interface AirportData {
  airports: Airport[];
  byCode: Map<string, Airport>;
  searchIndex: SearchEntry[];
}

/** A row of data/airports.json, in the order of its `fields`. */
export type AirportRow = [
  code: string,
  name: string,
  city: string,
  cityIt: string,
  /** Empty when the same as `code`. */
  cityCode: string,
  country: string,
  latitude: number,
  longitude: number,
  size: AirportSize,
  keywords: string,
];

export function toAirportData(rows: readonly AirportRow[]): AirportData {
  const entries = rows.map(
    ([
      code,
      name,
      city,
      cityIt,
      cityCode,
      country,
      lat,
      lon,
      size,
      keywords,
    ]) => ({
      airport: {
        code,
        name,
        city,
        cityIt,
        cityCode: cityCode || code,
        country,
        latitude: lat,
        longitude: lon,
        size,
      },
      keywords,
    }),
  );
  const airports = entries.map(({ airport }) => airport);
  return {
    airports,
    byCode: new Map(airports.map((airport) => [airport.code, airport])),
    searchIndex: createSearchIndex(entries),
  };
}

/**
 * The repo's airport list (the same file the server embeds), as its own
 * hashed chunk: it downloads the first time a picker needs it, then stays
 * cached by the browser.
 */
export async function loadAirportData(): Promise<AirportData> {
  const file = await import("../../../../data/airports.json");
  return toAirportData(file.default.airports as AirportRow[]);
}

/** The served city's name in the given language, English when there is no other. */
export function cityName(airport: Airport, language: string): string {
  return language === "it" && airport.cityIt ? airport.cityIt : airport.city;
}
