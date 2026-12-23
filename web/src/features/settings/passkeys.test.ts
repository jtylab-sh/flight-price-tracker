import { describe, expect, it } from "vitest";
import { ApiError } from "../../api";
import { addProblem, checkPasskeyName } from "./passkeys";

describe("checkPasskeyName", () => {
  it("follows the server: 1 to 64 characters, trimmed, no control characters", () => {
    expect(checkPasskeyName("  ")).toBe("required");
    expect(checkPasskeyName(" Phone ")).toBeNull();
    expect(checkPasskeyName("🔑".repeat(64))).toBeNull();
    expect(checkPasskeyName("a".repeat(65))).toBe("tooLong");
    expect(checkPasskeyName("a\u0007b")).toBe("controlCharacters");
    expect(checkPasskeyName("a\u0085b")).toBe("controlCharacters");
  });
});

describe("addProblem", () => {
  const refused = (status: number, code?: string) =>
    new ApiError(status, { status, title: "", detail: "", code } as never);

  it("tells the browser's and the server's refusals apart", () => {
    expect(addProblem(new DOMException("", "InvalidStateError"))).toBe(
      "onDevice",
    );
    expect(addProblem(new DOMException("", "SecurityError"))).toBe("address");
    expect(addProblem(refused(409, "passkeys_off"))).toBe("off");
    expect(addProblem(refused(422))).toBe("notSaved");
    expect(addProblem(refused(500))).toBe("failed");
    expect(addProblem(new TypeError("offline"))).toBe("failed");
  });
});
