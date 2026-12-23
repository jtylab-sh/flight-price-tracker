import { describe, expect, it } from "vitest";
import {
  changeStay,
  defaultSearch,
  exploreParams,
  monthChoices,
  readSearch,
  tripValues,
  writeSearch,
  type ExploreSearch,
  addToDraft,
  pending,
} from "./search";

const limits = { maxAirportPairs: 12, maxDaysAhead: 365, maxStayDays: 30 };
const today = "2026-12-22";
const search: ExploreSearch = {
  origins: ["MXP", "LIN", "BGY"],
  month: "2027-02",
  minDays: 5,
  maxDays: 7,
  maxPrice: 150,
  direct: true,
};
const read = (query: string) =>
  readSearch(new URLSearchParams(query), today, limits);

describe("months to explore", () => {
  it("run from this month to the last that starts within the days ahead", () => {
    const months = monthChoices(today, limits);
    expect(months[0]).toBe("2026-12");
    expect(months.at(-1)).toBe("2027-12");
    expect(months).toHaveLength(13);
  });

  it("cross the year", () => {
    expect(monthChoices("2027-11-30", { ...limits, maxDaysAhead: 40 })).toEqual(
      ["2027-11", "2027-12", "2028-01"],
    );
  });
});

describe("the default search", () => {
  it("leaves from the most recent trip's airports, next month, 5 to 7 days", () => {
    const trips = [
      { origins: ["FCO"], createdAt: "2026-12-01T10:00:00Z" },
      { origins: ["MXP", "BGY"], createdAt: "2026-12-20T10:00:00Z" },
      { origins: ["VCE"], createdAt: "2026-11-01T10:00:00Z" },
    ];
    expect(defaultSearch(trips, today)).toEqual({
      origins: ["MXP", "BGY"],
      month: "2027-01",
      minDays: 5,
      maxDays: 7,
      maxPrice: null,
      direct: false,
    });
  });

  it("has no airports without trips", () => {
    expect(defaultSearch([], "2027-12-31").origins).toEqual([]);
    expect(defaultSearch([], "2027-12-31").month).toBe("2028-01");
  });
});

describe("the address", () => {
  it("holds the whole search and reads it back", () => {
    const query = writeSearch(search).toString();
    expect(query).toBe(
      "from=MXP%2CLIN%2CBGY&month=2027-02&stay=5-7&price=150&direct=1",
    );
    expect(read(query)).toEqual({ values: search, bad: false });
  });

  it("leaves out an open price and direct", () => {
    const open = { ...search, maxPrice: null, direct: false };
    expect(writeSearch(open).toString()).toBe(
      "from=MXP%2CLIN%2CBGY&month=2027-02&stay=5-7",
    );
  });

  it("leaves missing parts to the defaults, and no airports to none", () => {
    expect(read("")).toEqual({ values: {}, bad: false });
    expect(read("from=")).toEqual({ values: { origins: [] }, bad: false });
    expect(read("from=mxp,MXP&stay=7")).toEqual({
      values: { origins: ["MXP"], minDays: 7, maxDays: 7 },
      bad: false,
    });
  });

  it("moves on to the current month when its own has just ended", () => {
    expect(read("month=2026-11")).toEqual({
      values: { month: "2026-12" },
      bad: false,
    });
  });

  it("reports parts it cannot use and keeps the rest", () => {
    for (const query of [
      "from=MXP,MALPENSA",
      `from=${Array.from({ length: 13 }, (_, i) => `A${String.fromCharCode(65 + i)}A`).join(",")}`,
      "month=2026-10",
      "month=2028-01",
      "month=feb",
      "stay=7-5",
      "stay=0-3",
      "stay=5-31",
      "stay=5-7-9",
      "price=0",
      "price=12.5",
      "direct=yes",
    ])
      expect(read(`${query}&month=2027-03`).bad, query).toBe(true);
    expect(read("month=2026-12&price=abc").values).toEqual({
      month: "2026-12",
    });
  });
});

describe("the request", () => {
  it("sends the price in minor units", () => {
    expect(exploreParams(search, "EUR")).toEqual({
      origins: "MXP,LIN,BGY",
      month: "2027-02",
      minStayDays: 5,
      maxStayDays: 7,
      maxPrice: 15000,
      direct: true,
    });
    expect(exploreParams(search, "JPY").maxPrice).toBe(150);
  });

  it("leaves out an open price and direct", () => {
    const open = exploreParams(
      { ...search, maxPrice: null, direct: false },
      "EUR",
    );
    expect(open).not.toHaveProperty("maxPrice");
    expect(open).not.toHaveProperty("direct");
  });
});

describe("changing the stay", () => {
  const stay = { minDays: 5, maxDays: 7 };
  it("moves the other field when they would cross", () => {
    expect(changeStay(stay, 9, 7)).toEqual({ minDays: 9, maxDays: 9 });
    expect(changeStay(stay, 5, 3)).toEqual({ minDays: 3, maxDays: 3 });
    expect(changeStay(stay, 4, 7)).toEqual({ minDays: 4, maxDays: 7 });
  });

  it("keeps an emptied field", () => {
    expect(changeStay(stay, null, 7)).toEqual(stay);
    expect(changeStay(stay, 5, null)).toEqual(stay);
  });
});

describe("a destination as a trip", () => {
  it("covers the month's departures and their returns", () => {
    expect(tripValues("LIS", search, today)).toEqual({
      origins: ["MXP", "LIN", "BGY"],
      destinations: ["LIS"],
      windowStart: "2027-02-01",
      windowEnd: "2027-03-07",
      minDays: 5,
      maxDays: 7,
      maxStops: 0,
    });
  });

  it("starts today in the current month, with any stops", () => {
    const now = { ...search, month: "2026-12", direct: false };
    const values = tripValues("LIS", now, today);
    expect(values.windowStart).toBe(today);
    expect(values.windowEnd).toBe("2027-01-07");
    expect(values.maxStops).toBeNull();
  });
});

describe("the number fields' changes", () => {
  const empty = { address: "?a", values: {} };

  it("make one search of a burst of steps", () => {
    let draft = addToDraft(empty, "?a", { maxPrice: 100 });
    draft = addToDraft(draft, "?a", { maxPrice: 110 });
    draft = addToDraft(draft, "?a", { minDays: 6, maxDays: 7 });
    expect(pending(draft, "?a")).toEqual({
      maxPrice: 110,
      minDays: 6,
      maxDays: 7,
    });
  });

  it("are done once their search is in the address", () => {
    const draft = addToDraft(empty, "?a", { maxPrice: 100 });
    // Searched: the address is now ?b, and a later change starts anew.
    expect(pending(draft, "?b")).toEqual({});
    expect(addToDraft(draft, "?b", { maxPrice: 150 })).toEqual({
      address: "?b",
      values: { maxPrice: 150 },
    });
  });

  it("are dropped when the address changes from elsewhere", () => {
    // Back to ?a before the change at ?b settled: only the new change.
    const draft = addToDraft(empty, "?b", { maxPrice: 100 });
    expect(pending(draft, "?a")).toEqual({});
    expect(pending(addToDraft(draft, "?a", { minDays: 3 }), "?a")).toEqual({
      minDays: 3,
    });
  });
});
