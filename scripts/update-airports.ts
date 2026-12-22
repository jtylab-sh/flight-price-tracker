#!/usr/bin/env node
// Rebuilds data/airports.json: airports with an IATA code and scheduled
// service from OurAirports (public domain), each with the city it serves, that
// city's IATA code and its Italian name from OpenTravelData (CC BY 4.0).
// Run from anywhere, then commit the diff:
//   node scripts/update-airports.ts
// Plain Node (fetch, fs), no dependencies. Every run gives the same file for
// the same sources, so a diff shows only real changes.
import { writeFile } from "node:fs/promises";
import { download, optdRecords, toRecords } from "./sources.ts";

const OURAIRPORTS =
  "https://davidmegginson.github.io/ourairports-data/airports.csv";
const OPTD =
  "https://raw.githubusercontent.com/opentraveldata/opentraveldata/master/opentraveldata/optd_por_public.csv";
const OUTPUT = new URL("../data/airports.json", import.meta.url);
const SIZES: Record<string, string> = {
  large_airport: "large",
  medium_airport: "medium",
  small_airport: "small",
};
const FIELDS = [
  "code",
  "name",
  "city",
  "cityIt",
  // Empty when it is the airport's own code (FNC serves FNC).
  "cityCode",
  "country",
  "latitude",
  "longitude",
  "size",
  "keywords",
];
// Known airports, to catch a broken download or a changed column layout.
const LANDMARKS: Record<string, [number, number, string]> = {
  MXP: [45.63, 8.73, "MIL"],
  LIN: [45.45, 9.28, "MIL"],
  BGY: [45.67, 9.71, "MIL"],
  FNC: [32.7, -16.77, ""],
};

/** One airport as written: the columns of `FIELDS`. */
type Airport = [
  code: string,
  name: string,
  city: string,
  cityIt: string,
  cityCode: string,
  country: string,
  latitude: number,
  longitude: number,
  size: string | undefined,
  keywords: string,
];

type OurAirport = Record<
  | "iata_code"
  | "name"
  | "municipality"
  | "iso_country"
  | "latitude_deg"
  | "longitude_deg"
  | "type"
  | "keywords"
  | "scheduled_service",
  string
>;

interface Served {
  airportCity: Map<string, string>;
  cities: Map<string, { name: string; italian: string }>;
}

/** RFC 4180 CSV: quoted fields may hold commas, quotes ("") and newlines. */
function parseCsv(text: string): string[][] {
  const rows: string[][] = [];
  let row: string[] = [];
  let field = "";
  let quoted = false;
  for (let i = 0; i < text.length; i++) {
    const char = text[i];
    if (quoted) {
      if (char === '"' && text[i + 1] === '"') field += text[++i];
      else if (char === '"') quoted = false;
      else field += char;
    } else if (char === '"') quoted = true;
    else if (char === ",") {
      row.push(field);
      field = "";
    } else if (char === "\n") {
      rows.push([...row, field]);
      row = [];
      field = "";
    } else if (char !== "\r") field += char;
  }
  if (field || row.length) rows.push([...row, field]);
  return rows;
}

const normalize = (text: string) =>
  text.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();
const words = (text: string) =>
  normalize(text)
    .split(/[^\p{L}\p{N}]+/u)
    .filter(Boolean);

/**
 * OpenTravelData's alt_name_section is `lang|name|flags` entries joined by
 * `=`; flag `p` marks the preferred name, `h` a historical one.
 */
function italianName(section: string): string {
  const names = section
    .split("=")
    .map((entry) => entry.split("|"))
    .filter(
      ([lang, name, flags = ""]) =>
        lang === "it" && name && !flags.includes("h"),
    );
  return (
    (names.find(([, , flags = ""]) => flags.includes("p")) ?? names[0])?.[1] ??
    ""
  );
}

/** Served city code by airport code, and city names by city code. */
function servedCities(text: string): Served {
  const airportCity: Served["airportCity"] = new Map();
  const cities: Served["cities"] = new Map();
  type Place =
    | "envelope_id"
    | "iata_code"
    | "location_type"
    | "city_code_list"
    | "name"
    | "alt_name_section";
  // Current points of reference only: an envelope id marks a retired one.
  for (const record of optdRecords<Place>(text)) {
    if (record.envelope_id || !record.iata_code) continue;
    const code = record.iata_code;
    if (record.location_type.includes("A") && !airportCity.has(code))
      airportCity.set(code, record.city_code_list.split(",")[0] ?? "");
    if (record.location_type.includes("C") && !cities.has(code))
      cities.set(code, {
        name: record.name,
        italian: italianName(record.alt_name_section),
      });
  }
  return { airportCity, cities };
}

const isLatin = (text: string) =>
  !/[^\p{Script=Latin}\p{Script=Common}\p{M}]/u.test(text);

/** Source keywords in Latin script, minus words the name or city already has. */
function extraKeywords(keywords: string, known: string[]): string {
  const seen = new Set(known.flatMap(words));
  const extra: string[] = [];
  for (const keyword of keywords.split(",").filter(isLatin))
    for (const word of keyword.trim().split(/\s+/))
      for (const part of words(word))
        if (!seen.has(part)) {
          seen.add(part);
          extra.push(word);
        }
  return extra.join(" ");
}

const round = (degrees: string) => Math.round(Number(degrees) * 100) / 100;

function toAirport(
  record: OurAirport,
  { airportCity, cities }: Served,
): Airport {
  const cityCode = airportCity.get(record.iata_code) ?? "";
  const served = cities.get(cityCode);
  const city = served?.name || record.municipality;
  const cityIt =
    served?.italian && served.italian !== city ? served.italian : "";
  return [
    record.iata_code,
    record.name,
    city,
    cityIt,
    cityCode === record.iata_code ? "" : cityCode,
    record.iso_country,
    round(record.latitude_deg),
    round(record.longitude_deg),
    SIZES[record.type],
    extraKeywords(record.keywords, [
      record.name,
      city,
      cityIt,
      record.iata_code,
      cityCode,
    ]),
  ];
}

function checkRow(row: Airport) {
  const [code, name, , , cityCode, country, lat, lon, size] = row;
  const valid =
    /^[A-Z]{3}$/.test(code) &&
    name !== "" &&
    /^([A-Z]{3})?$/.test(cityCode) &&
    /^[A-Z]{2}$/.test(country) &&
    Number.isFinite(lat) &&
    Math.abs(lat) <= 90 &&
    Number.isFinite(lon) &&
    Math.abs(lon) <= 180 &&
    Object.values(SIZES).includes(size ?? "");
  if (!valid) throw new Error(`invalid row: ${JSON.stringify(row)}`);
}

function check(airports: Airport[], withCity: number) {
  if (airports.length < 3000 || airports.length > 6000)
    throw new Error(`implausible airport count: ${airports.length}`);
  airports.forEach(checkRow);
  const codes = airports.map((row) => row[0]);
  const repeated = codes.filter((code, i) => codes[i - 1] === code);
  if (repeated.length) throw new Error(`repeated codes: ${repeated.join(" ")}`);
  if (withCity < airports.length * 0.9)
    throw new Error(`only ${withCity} airports have a served city`);
  for (const [code, [lat, lon, cityCode]] of Object.entries(LANDMARKS)) {
    const row = airports.find((airport) => airport[0] === code);
    if (!row) throw new Error(`${code} missing`);
    if (Math.abs(row[6] - lat) > 0.05 || Math.abs(row[7] - lon) > 0.05)
      throw new Error(`${code} has odd coordinates: ${row[6]}, ${row[7]}`);
    if (row[4] !== cityCode) throw new Error(`${code} serves ${row[4]}`);
  }
}

const [ourAirports, optd] = await Promise.all([
  download(OURAIRPORTS),
  download(OPTD),
]);
const served = servedCities(optd);
const airports = toRecords<keyof OurAirport>(parseCsv(ourAirports))
  .filter(
    (record) =>
      /^[A-Z]{3}$/.test(record.iata_code) &&
      record.scheduled_service === "yes" &&
      record.type in SIZES,
  )
  .map((record) => toAirport(record, served))
  .sort((a, b) => (a[0] < b[0] ? -1 : a[0] > b[0] ? 1 : 0));
const withCity = airports.filter(([code]) =>
  served.airportCity.has(code),
).length;
check(airports, withCity);

// One airport per line, so a refresh shows up as a readable diff.
const header = {
  sources: [
    "OurAirports, https://ourairports.com/data/ (public domain)",
    "OpenTravelData, https://github.com/opentraveldata/opentraveldata (CC BY 4.0, https://creativecommons.org/licenses/by/4.0/): served city, its IATA code and Italian name; selected and merged by scripts/update-airports.ts",
  ],
  fields: FIELDS,
  note: "cityCode is empty when it equals code",
};
const head = JSON.stringify(header).slice(0, -1);
const lines = airports.map((airport) => JSON.stringify(airport)).join(",\n");
await writeFile(OUTPUT, `${head},"airports":[\n${lines}\n]}\n`);
console.log(
  `wrote ${airports.length} airports (${withCity} with a served city) to data/airports.json`,
);
