import { describe, expect, it } from "vitest";
import { ApiError } from "../../api";
import {
  airlineOption,
  listHint,
  matchAirlines,
  saveFailure,
  shownLists,
  type SafetyList,
} from "./airlines";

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

describe("shownLists", () => {
  const eu: SafetyList = {
    id: "eu",
    date: "2026-12-11",
    airlines: 53,
    link: "https://example.com/eu",
    checkedAt: null,
    failingSince: null,
    on: false,
  };
  const on = (saving?: Parameters<typeof shownLists>[1]) =>
    shownLists([eu], saving).map((list) => list.on);

  it("shows the saved choice, unless a save under way changes the lists", () => {
    expect(on()).toEqual([false]);
    expect(on({ airlines: { add: ["FR"] } })).toEqual([false]);
    expect(on({ safetyLists: { add: ["eu"] } })).toEqual([true]);
    const off = { safetyLists: { remove: ["eu" as const] } };
    expect(shownLists([{ ...eu, on: true }], off)[0]?.on).toBe(false);
  });
});

describe("listHint", () => {
  const eu: SafetyList = {
    id: "eu",
    date: "2026-12-11",
    airlines: 53,
    link: "https://example.com/eu",
    checkedAt: null,
    failingSince: null,
    on: true,
  };
  const read = {
    ...eu,
    checkedAt: "2026-12-15T08:00:00Z",
    failingSince: "2026-12-22T08:00:00Z",
  };

  it("says the count and date, then when it was read and since when it fails", () => {
    expect(listHint(eu, true).map(({ key }) => key)).toEqual(["listCount"]);
    const hint = listHint(read, true);
    expect(hint.map(({ key }) => key)).toEqual([
      "listCount",
      "listChecked",
      "listFailing",
    ]);
    expect(hint[0]).toMatchObject({ count: 53 });
    expect(hint[0]?.date.getDate()).toBe(11);
    expect(hint[2]?.date.toISOString()).toBe("2026-12-22T08:00:00.000Z");
  });

  it("leaves the server's refresh to the admin", () => {
    expect(listHint(read, false).map(({ key }) => key)).toEqual(["listCount"]);
  });
});
