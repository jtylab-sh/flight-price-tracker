import { describe, expect, it } from "vitest";
import { rowAfter } from "./rowAfter";

const rows = (...ids: number[]) => ids.map((id) => ({ id }));

describe("rowAfter", () => {
  it("is the row that took the removed one's place, or the new last one", () => {
    expect(rowAfter(rows(1, 2, 3), rows(2, 3), 1)).toBe(0);
    expect(rowAfter(rows(1, 2, 3), rows(1, 3), 2)).toBe(1);
    expect(rowAfter(rows(1, 2, 3), rows(1, 2), 3)).toBe(1);
    expect(rowAfter(rows(1), [], 1)).toBe(-1);
  });

  it("is nothing when a row goes that nobody removed here", () => {
    expect(rowAfter(rows(1, 2, 3), rows(2, 3), null)).toBeNull();
    // Removed one before: the list has changed again since, by itself.
    expect(rowAfter(rows(2, 3), rows(3), 1)).toBeNull();
  });

  it("waits until the list is read again", () => {
    expect(rowAfter(rows(1, 2), rows(1, 2), 1)).toBeNull();
  });
});
