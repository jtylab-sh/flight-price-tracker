import { describe, expect, it } from "vitest";
import { ApiError } from "../../api";
import {
  checkNewPassword,
  checkRepeat,
  checkUsername,
  submitProblem,
} from "./validation";

describe("account checks", () => {
  it("need a username of at most 64 characters", () => {
    expect(checkUsername("  ")).toBe("required");
    expect(checkUsername(" ada ")).toBeNull();
    expect(checkUsername("a".repeat(65))).toBe("usernameTooLong");
  });

  it("need a password of 12 characters, counted like the server", () => {
    expect(checkNewPassword("")).toBe("required");
    expect(checkNewPassword("eleven char")).toBe("passwordTooShort");
    expect(checkNewPassword("twelve chars")).toBeNull();
    // Six emoji are twelve UTF-16 units but six characters.
    expect(checkNewPassword("🛫".repeat(6))).toBe("passwordTooShort");
  });

  it("need the repeated password to match", () => {
    expect(checkRepeat("abc", "abd")).toBe("passwordsDiffer");
    expect(checkRepeat("abc", "abc")).toBeNull();
  });
});

describe("submitProblem", () => {
  const problem = (error: unknown) => submitProblem(error, "wrongSetupCode");

  it("names what went wrong, by status", () => {
    expect(problem(new ApiError(401, undefined))).toBe("wrongSetupCode");
    expect(problem(new ApiError(409, undefined))).toBe("alreadySetUp");
    expect(problem(new ApiError(429, undefined))).toBe("throttled");
    expect(problem(new ApiError(503, undefined))).toBe("busy");
    expect(problem(new ApiError(500, undefined))).toBe("generic");
    expect(problem(new TypeError("offline"))).toBe("generic");
  });
});
