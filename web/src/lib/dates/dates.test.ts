import { describe, expect, it } from "vitest";
import { addDays, dateToDay, dayToDate, daysBetween, utcDay } from ".";

describe("calendar days", () => {
  it("reads a day as local midnight and writes it back", () => {
    const date = dayToDate("2027-01-28");
    expect([date.getFullYear(), date.getMonth(), date.getDate()]).toEqual([
      2027, 0, 28,
    ]);
    expect(dateToDay(date)).toBe("2027-01-28");
  });

  it("counts whole days, across months and clock changes", () => {
    expect(daysBetween("2027-01-28", "2027-02-04")).toBe(7);
    expect(daysBetween("2027-03-27", "2027-03-29")).toBe(2);
    expect(daysBetween("2027-02-04", "2027-01-28")).toBe(-7);
  });
});

describe("addDays", () => {
  it("moves across months and years, both ways", () => {
    expect(addDays("2027-01-28", 7)).toBe("2027-02-04");
    expect(addDays("2027-01-01", -1)).toBe("2026-12-31");
  });
});

describe("utcDay", () => {
  it("is the day in UTC, whatever the local zone", () => {
    expect(utcDay(Date.parse("2027-01-11T23:30:00-05:00"))).toBe("2027-01-12");
    expect(utcDay(Date.parse("2027-01-12T00:30:00+02:00"))).toBe("2027-01-11");
  });
});
