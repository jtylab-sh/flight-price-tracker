import { describe, expect, it } from "vitest";
import { loadAirportData } from "./airports";
import { searchAirports } from "./search";

// The real data file, so a refresh that breaks these cases fails here.
const data = await loadAirportData();

const codes = (query: string, limit?: number) =>
  searchAirports(data.searchIndex, query, limit).map(({ code }) => code);

describe("searchAirports", () => {
  it("puts the exact airport code first, in any case", () => {
    expect(codes("mxp")[0]).toBe("MXP");
    expect(codes("LIN")[0]).toBe("LIN");
  });

  it("expands a city code to the city's airports", () => {
    expect(codes("MIL", 3).sort()).toEqual(["BGY", "LIN", "MXP"]);
  });

  it("finds Milan's airports in English and Italian", () => {
    for (const query of ["milan", "Milano", "MILANO "]) {
      expect(codes(query, 3).sort()).toEqual(["BGY", "LIN", "MXP"]);
    }
  });

  it.each([
    ["roma", ["FCO", "CIA"]],
    ["londra", ["LHR", "LGW"]],
    ["parigi", ["CDG", "ORY"]],
    ["praga", ["PRG"]],
    ["mosca", ["SVO", "DME"]],
    ["bruxelles", ["BRU"]],
    ["atene", ["ATH"]],
    ["monaco", ["MUC"]],
    ["bergamo", ["BGY"]],
    ["madeira", ["FNC"]],
  ])("finds %s by its Italian or local name", (query, expected) => {
    expect(codes(query)).toEqual(expect.arrayContaining(expected));
  });

  it("puts a whole city name before a word in a longer one", () => {
    const london = codes("london");
    expect(london.indexOf("LHR")).toBeLessThan(london.indexOf("ELS"));
    expect(london.indexOf("LGW")).toBeLessThan(london.indexOf("ELS"));
    const bari = codes("bari");
    expect(bari[0]).toBe("BRI");
    expect(bari.indexOf("BRI")).toBeLessThan(bari.indexOf("BRC"));
  });

  it("offers cities next to codes for short input", () => {
    const ro = codes("ro");
    expect(ro).toContain("FCO");
    expect(ro).toContain("ROB");
  });

  it("ranks what starts with a single letter before initials", () => {
    const m = searchAirports(data.searchIndex, "m");
    expect(m).toHaveLength(8);
    for (const { code, city, cityIt } of m) {
      expect(`${code} ${city} ${cityIt}`).toMatch(/\bM/);
    }
  });

  it("matches the start of a word in the name", () => {
    expect(codes("malpe")).toEqual(["MXP"]);
  });

  it("ignores accents on either side", () => {
    expect(codes("sao paulo")).toContain("GRU");
    expect(codes("São Paulo")).toEqual(codes("sao paulo"));
  });

  it("does not stretch words into others", () => {
    expect(codes("romania")).not.toContain("ROR");
  });

  it("returns nothing for an empty query", () => {
    expect(codes("  ")).toEqual([]);
  });
});
