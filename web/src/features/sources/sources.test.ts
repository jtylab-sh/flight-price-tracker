import { describe, expect, it } from "vitest";
import {
  capsOf,
  checkState,
  explainedSources,
  failureKey,
  reportRows,
  showReport,
  sourceKey,
  sourceStatus,
  usageOf,
  type SourceCheck,
  type SourceInfo,
} from "./sources";

const now = Date.parse("2027-01-10T12:00:00Z");
const later = "2027-01-10T15:00:00Z";
const earlier = "2027-01-10T09:00:00Z";

const check = (change: Partial<SourceCheck>): SourceCheck => ({
  source: "travelpayouts",
  outcome: "answered",
  skipped: null,
  failure: null,
  hold: null,
  prices: 3,
  leftOut: 0,
  faresOut: 0,
  faresBack: 0,
  ...change,
});

const info = (change: Partial<SourceInfo>): SourceInfo => ({
  source: "travelpayouts",
  configured: true,
  off: null,
  setting: "TRAVELPAYOUTS_TOKEN",
  staleAfterHours: 48,
  monthlyCap: null,
  dailyShare: null,
  tripIntervalHours: null,
  callsThisMonth: null,
  callsToday: null,
  hold: null,
  resetsAt: "2027-02-01T00:00:00Z",
  ...change,
});

// What a newer server may send: values this build has never heard of.
const unknown = (value: string) => value as never;

describe("names of values from the server", () => {
  it("fall back to a neutral key for values this build does not know", () => {
    expect(sourceKey("ryanair")).toBe("ryanair");
    expect(sourceKey("kiwi")).toBe("other");
    expect(sourceKey("toString")).toBe("other");
    expect(failureKey("token_refused")).toBe("token_refused");
    expect(failureKey("quota_gone")).toBe("other");
  });
});

describe("checkState answers", () => {
  it("words an answer with its prices and those its filters left out", () => {
    expect(checkState(check({ prices: 0 }), undefined, now)).toEqual({
      key: "answered",
      prices: 0,
      leftOut: 0,
      found: null,
    });
    const filtered = check({ prices: 4, leftOut: 2 });
    expect(checkState(filtered, undefined, now)).toEqual({
      key: "answered",
      prices: 4,
      leftOut: 2,
      found: null,
    });
  });
});

describe("checkState", () => {
  const serpapi = info({
    source: "serpapi",
    monthlyCap: 250,
    tripIntervalHours: 24,
  });

  it("gives each skip its reason, and an unknown one a plain skip", () => {
    const reasons = [
      "monthly_cap",
      "daily_share",
      "currency",
      "no_dates",
    ] as const;
    for (const reason of reasons) {
      const skipped = check({ outcome: "skipped", skipped: reason });
      expect(checkState(skipped, undefined, now)).toEqual({ key: reason });
    }
    const newer = check({ outcome: "skipped", skipped: unknown("weekend") });
    expect(checkState(newer, undefined, now)).toEqual({ key: "skipped" });
  });

  it("gives a trip interval skip its hours, a plain skip without them", () => {
    const skipped = check({ outcome: "skipped", skipped: "trip_interval" });
    expect(checkState(skipped, serpapi, now)).toEqual({
      key: "trip_interval",
      hours: 24,
    });
    expect(checkState(skipped, undefined, now)).toEqual({ key: "skipped" });
    const noInterval = info({ source: "serpapi" });
    expect(checkState(skipped, noInterval, now)).toEqual({ key: "skipped" });
  });

  it("never calls a held source failed: held, then was held", () => {
    const held = (until: string) =>
      check({
        outcome: "failed",
        failure: "rate_limited",
        hold: { until, reason: "rate_limited" },
      });
    const state = (until: string) => checkState(held(until), undefined, now);
    expect(state(later)).toEqual({ key: "held", until: later });
    expect(state(earlier)).toEqual({ key: "wasHeld" });
  });

  it("gives a failure its reason, an unknown one a neutral reason", () => {
    const failed = (failure: string) =>
      checkState(
        check({ outcome: "failed", failure: unknown(failure) }),
        undefined,
        now,
      );
    expect(failed("token_refused")).toEqual({
      key: "failed",
      failure: "token_refused",
    });
    expect(failed("quota_gone")).toEqual({ key: "failed", failure: "other" });
  });

  it("has a neutral state for an outcome this build does not know", () => {
    const newer = check({ outcome: unknown("queued") });
    expect(checkState(newer, undefined, now)).toEqual({ key: "unknown" });
  });
});

describe("capsOf and usageOf", () => {
  const serpapi = info({
    source: "serpapi",
    monthlyCap: 250,
    dailyShare: 9,
    tripIntervalHours: 24,
    callsThisMonth: 12,
    callsToday: 1,
  });

  it("are there only for a configured source with a quota", () => {
    expect(capsOf(serpapi)).toEqual({ monthly: 250, hours: 24 });
    expect(usageOf(serpapi)).toEqual({
      month: 12,
      cap: 250,
      today: 1,
      share: 9,
      resetsAt: serpapi.resetsAt,
    });
    const off = { ...serpapi, configured: false, off: "no_key" as const };
    expect(capsOf(off)).toBe(null);
    expect(usageOf(off)).toBe(null);
    expect(capsOf(info({}))).toBe(null);
    expect(usageOf(info({}))).toBe(null);
  });

  it("leave the use out for anyone but the admin", () => {
    const user = {
      ...serpapi,
      dailyShare: null,
      callsThisMonth: null,
      callsToday: null,
    };
    expect(capsOf(user)).toEqual({ monthly: 250, hours: 24 });
    expect(usageOf(user)).toBe(null);
  });
});

describe("reportRows and showReport", () => {
  const travelpayouts = info({});
  const serpapi = info({ source: "serpapi", configured: false, off: "no_key" });
  const ryanair = info({ source: "ryanair" });

  it("adds a chosen source the server does not have, once it is known", () => {
    const report = [check({})];
    const chosen = ["serpapi", "travelpayouts"] as const;
    expect(reportRows(report, chosen, undefined, now)).toHaveLength(1);
    const rows = reportRows(report, chosen, [serpapi, travelpayouts], now);
    expect(rows.map(({ source, state }) => [source, state.key])).toEqual([
      ["travelpayouts", "answered"],
      ["serpapi", "notSetUp"],
    ]);
  });

  it("explains only the known sources the trip asks", () => {
    const rows = reportRows(
      [check({ source: "ryanair" }), check({ source: unknown("kiwi") })],
      ["serpapi"],
      [serpapi, travelpayouts, ryanair],
      now,
    );
    expect(explainedSources(rows)).toEqual(["ryanair"]);
  });

  it("is hidden on a server with one source and before any check", () => {
    const one = reportRows([check({})], null, [travelpayouts, serpapi], now);
    expect(showReport(one, [travelpayouts, serpapi])).toBe(false);
    expect(showReport(one, [travelpayouts, ryanair])).toBe(true);
    expect(showReport([], [travelpayouts, ryanair])).toBe(false);
    const two = reportRows(
      [check({}), check({ source: "ryanair" })],
      null,
      undefined,
      now,
    );
    expect(showReport(two, undefined)).toBe(true);
  });
});

describe("sourceStatus", () => {
  it("says on, held, or off and why", () => {
    expect(sourceStatus(info({}), now)).toEqual({ key: "on" });
    const hold = { until: later, reason: "bad_answer" } as const;
    expect(sourceStatus(info({ hold }), now)).toEqual({
      key: "held",
      until: later,
    });
    const ended = { until: earlier, reason: "bad_answer" } as const;
    expect(sourceStatus(info({ hold: ended }), now)).toEqual({ key: "on" });
    const off = (why: string) =>
      sourceStatus(info({ configured: false, off: unknown(why) }), now);
    expect(off("no_key")).toEqual({ key: "noKey" });
    expect(off("not_enabled")).toEqual({ key: "notEnabled" });
    expect(off("banned")).toEqual({ key: "off" });
  });
});
