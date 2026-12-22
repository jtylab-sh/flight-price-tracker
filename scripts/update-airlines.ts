#!/usr/bin/env node
// Rebuilds data/airlines.tsv: the name of each two character IATA airline
// code in use today, and its holder's ICAO designator, from OpenTravelData
// (CC BY 4.0). The server maps official safety lists, which name airlines by
// ICAO designator, through it.
// Run from anywhere, then commit the diff:
//   node scripts/update-airlines.ts
// Plain Node (fetch, fs), no dependencies.
import { writeFile } from "node:fs/promises";
import { download, optdRecords } from "./sources.ts";

const OPTD =
  "https://raw.githubusercontent.com/opentraveldata/opentraveldata/master/opentraveldata/optd_airlines.csv";
const OUTPUT = new URL("../data/airlines.tsv", import.meta.url);
// Some `air-` records are booking systems (D) or ground or IT services (G).
const NOT_CARRIERS = ["D", "G"];
// Legal forms and certificate markers at the end of a name, which travellers
// never see: "Lufthansa City Airlines GmbH", "Eastern Airlines, LLC".
const LEGAL_FORM =
  /,?\s+(AOC|GmbH|AG|Ltd|Limited|LLC|Inc|Corp|PLC|JSC|S\.?A|S\.?p\.?A|S\.?R\.?L|B\.?V|N\.?V|Pty|Ltda)\.?$/i;
// Brands the rule above cannot derive. Keep this list short.
const RENAMES: Record<string, string> = {
  DY: "Norwegian", // "Norwegian Air Shuttle AOC"
  D8: "Norwegian", // "Norwegian Air Sweden AOC"
};
// Known codes, to catch a broken download or a changed column layout.
const LANDMARKS: Record<string, string> = {
  FR: "Ryanair",
  W4: "Wizz Air Malta",
  DY: "Norwegian",
  VL: "Lufthansa City Airlines",
  U2: "easyJet",
  TP: "TAP Air Portugal",
  AZ: "ITA Airways",
  LH: "Lufthansa",
};

type Airline = Record<
  | "pk"
  | "env_id"
  | "validity_from"
  | "validity_to"
  | "2char_code"
  | "3char_code"
  | "name"
  | "type"
  | "flt_freq",
  string
>;

const today = new Date().toISOString().slice(0, 10);

/** In service today: not retired (no envelope id) and inside its validity. */
const isCurrent = (record: Airline) =>
  !record.env_id &&
  (!record.validity_from || record.validity_from <= today) &&
  (!record.validity_to || record.validity_to >= today);

/**
 * IATA codes are reused, and a few are shared by more than one current
 * holder. Order of preference: a passenger carrier (type empty or with P)
 * over cargo and the rest, then more flights, then the most recent
 * holder, then the record key, so the same file always gives the same pick.
 */
function preferred(a: Airline, b: Airline) {
  const passengers = (record: Airline) =>
    record.type === "" || record.type.includes("P") ? 0 : 1;
  return (
    passengers(a) - passengers(b) ||
    Number(b.flt_freq || 0) - Number(a.flt_freq || 0) ||
    b.validity_from.localeCompare(a.validity_from) ||
    a.pk.localeCompare(b.pk)
  );
}

type Row = [code: string, name: string, icao: string];

function airlines(text: string): Row[] {
  const byCode = new Map<string, Airline>();
  for (const record of optdRecords<keyof Airline>(text)) {
    const code = record["2char_code"];
    const name = RENAMES[code] ?? record.name.trim().replace(LEGAL_FORM, "");
    // The key says what a record is: `air-` for airlines, others for booking
    // systems, rail, buses and IT services.
    if (!record.pk.startsWith("air-") || !isCurrent(record)) continue;
    if (NOT_CARRIERS.includes(record.type)) continue;
    if (!/^[A-Z0-9]{2}$/.test(code) || !name) continue;
    const held = byCode.get(code);
    if (!held || preferred(record, held) < 0)
      byCode.set(code, { ...record, name });
  }
  return [...byCode]
    .map(([code, record]): Row => [
      code,
      record.name,
      /^[A-Z]{3}$/.test(record["3char_code"]) ? record["3char_code"] : "",
    ])
    .sort(([a], [b]) => (a < b ? -1 : 1));
}

function check(rows: Row[]) {
  if (rows.length < 500 || rows.length > 2000)
    throw new Error(`implausible airline count: ${rows.length}`);
  for (const [, name] of rows)
    // A comma would break the alert's comma separated details line.
    if (/[\t\n,]/.test(name)) throw new Error(`odd name: ${name}`);
  const names = new Map(rows.map(([code, name]) => [code, name]));
  for (const [code, name] of Object.entries(LANDMARKS))
    if (names.get(code) !== name)
      throw new Error(`${code} is ${names.get(code)}, not ${name}`);
}

const rows = airlines(await download(OPTD));
check(rows);

// One airline per line, sorted by code: the server searches it in place.
const header = [
  "# OpenTravelData, https://github.com/opentraveldata/opentraveldata (CC BY 4.0, https://creativecommons.org/licenses/by/4.0/)",
  "# optd_airlines.csv: current two character IATA codes and names, selected by scripts/update-airlines.ts",
  "# code<TAB>name<TAB>ICAO designator of that holder, empty when it has none",
];
const lines = rows.map((row) => row.join("\t"));
await writeFile(OUTPUT, [...header, ...lines, ""].join("\n"));
console.log(`wrote ${rows.length} airlines to data/airlines.tsv`);
