import { describe, expect, it } from "vitest";
import { nextPage } from "./enter";

const next = (address: string) =>
  nextPage(`?next=${encodeURIComponent(address)}`);

describe("nextPage", () => {
  it("is the app's page that was asked for", () => {
    for (const address of [
      "/trips/12/edit",
      "/settings/people",
      "/explore?from=MXP,LIN&month=2027-02&stay=5-7&direct=1",
    ])
      expect(next(address)).toBe(address);
  });

  it("is the list for no address, or for one that could lead elsewhere", () => {
    expect(nextPage("")).toBe("/trips");
    for (const address of [
      "/",
      "trips",
      "//evil.example",
      "/\\evil.example",
      "/.//evil.example",
      "/trips/..//evil.example",
      "https://evil.example/trips",
      "javascript:alert(1)",
      "/trips\n//evil.example",
    ])
      expect(next(address)).toBe("/trips");
  });
});
