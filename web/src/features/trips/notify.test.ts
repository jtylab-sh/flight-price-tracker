import { describe, expect, it } from "vitest";
import { notifyChoices, notifyList, notifyOff } from "./notify";

describe("notify", () => {
  it("maps the switches to the checkboxes and back", () => {
    const choices = { newLowAlerts: false, weeklyDigest: true };
    expect(notifyList(choices)).toEqual(["weeklyDigest"]);
    expect(notifyChoices(notifyList(choices))).toEqual(choices);
    expect(notifyChoices([])).toEqual({
      newLowAlerts: false,
      weeklyDigest: false,
    });
  });

  it("says what a trip does not send", () => {
    const off = (newLowAlerts: boolean, weeklyDigest: boolean) =>
      notifyOff({ newLowAlerts, weeklyDigest });
    expect(off(true, true)).toBe(null);
    expect(off(false, true)).toBe("newLow");
    expect(off(true, false)).toBe("digest");
    expect(off(false, false)).toBe("both");
    expect(notifyOff({})).toBe(null);
  });
});
