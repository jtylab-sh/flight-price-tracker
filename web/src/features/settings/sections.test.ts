import { describe, expect, it } from "vitest";
import { settingsSections } from "./sections";

describe("settingsSections", () => {
  it("hides only the server's parts, sources and people, from others", () => {
    const others = settingsSections(false);
    expect(
      settingsSections(true).filter((section) => !others.includes(section)),
    ).toEqual(["sources", "people"]);
  });
});
