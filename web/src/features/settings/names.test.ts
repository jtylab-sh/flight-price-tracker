import { describe, expect, it } from "vitest";
import { checkName } from "./names";

describe("checkName", () => {
  it("follows the server: 1 to 64 characters, trimmed, no control characters", () => {
    expect(checkName("  ")).toBe("required");
    expect(checkName(" Phone ")).toBeNull();
    expect(checkName("🔑".repeat(64))).toBeNull();
    expect(checkName("a".repeat(65))).toBe("tooLong");
    expect(checkName("a\u0007b")).toBe("controlCharacters");
    expect(checkName("a\u0085b")).toBe("controlCharacters");
  });
});
