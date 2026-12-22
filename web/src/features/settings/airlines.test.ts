import { describe, expect, it } from "vitest";
import { ApiError } from "../../api";
import { airlineOption, matchAirlines, saveFailure } from "./airlines";

const airlines = [
  { code: "D8", name: "Norwegian" },
  { code: "DY", name: "Norwegian" },
  { code: "FR", name: "Ryanair" },
  { code: "U2", name: "easyJet" },
  { code: "EC", name: "easyJet Europe" },
  { code: "W4", name: "Wizz Air Malta" },
  { code: "W6", name: "Wizz Air" },
  { code: "TP", name: "TAP Air Portugal" },
  { code: "XX", name: "Société Aérienne" },
  { code: "ZZ", name: null },
];
const codes = (text: string, blocked: string[] = []) =>
  matchAirlines(airlines, text, blocked).map(({ code }) => code);

describe("matchAirlines", () => {
  it("lists every airline that shares a name, each with its code", () => {
    expect(codes("Norwegian")).toEqual(["D8", "DY"]);
    expect(codes("easyjet")).toEqual(["U2", "EC"]);
  });

  it("puts an exact name or code first, then names that start with it", () => {
    expect(codes("wizz air")).toEqual(["W6", "W4"]);
    expect(codes(" fr ")).toEqual(["FR"]);
    expect(codes("air")).toEqual(["FR", "W4", "W6", "TP"]);
  });

  it("matches a code by its start, and names case and accents aside", () => {
    expect(codes("w")).toEqual(["W4", "W6", "D8", "DY"]);
    expect(codes("ZZ")).toEqual(["ZZ", "W4", "W6"]);
    expect(codes("aerienne")).toEqual(["XX"]);
    expect(codes("SOCIETE")).toEqual(["XX"]);
  });

  it("leaves out blocked airlines, and has nothing for no text", () => {
    expect(codes("norwegian", ["D8"])).toEqual(["DY"]);
    expect(codes("  ")).toEqual([]);
    expect(codes("Alitalia")).toEqual([]);
  });
});

describe("blocked airlines", () => {
  it("shows an airline by name and code, or by code alone", () => {
    expect(airlineOption({ code: "FR", name: "Ryanair" })).toBe("Ryanair (FR)");
    expect(airlineOption({ code: "ZZ", name: null })).toBe("ZZ");
  });

  it("words a refused code apart from other failures", () => {
    const refused = new ApiError(422, {
      status: 422,
      title: "Unprocessable Entity",
      detail: "invalid",
      errors: [{ field: "airlines", code: "unknown_airline" }],
    });
    expect(saveFailure(refused)).toBe("unknown_airline");
    expect(saveFailure(new Error("offline"))).toBe("saveFailed");
  });
});
