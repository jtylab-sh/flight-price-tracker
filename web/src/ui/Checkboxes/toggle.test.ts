import { describe, expect, it } from "vitest";
import { toggle } from "./toggle";

const ids = ["a", "b", "c"];

describe("toggle", () => {
  it("keeps the items' order whatever the order of the clicks", () => {
    expect(toggle(["c"], ids, "a", true)).toEqual(["a", "c"]);
    expect(toggle(["a", "c"], ids, "a", false)).toEqual(["c"]);
  });

  it("keeps values that are not among the items", () => {
    expect(toggle(["new", "b"], ids, "a", true)).toEqual(["a", "b", "new"]);
    expect(toggle(["new", "b"], ids, "b", false)).toEqual(["new"]);
  });
});
