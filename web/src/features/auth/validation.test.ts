import { describe, expect, it } from "vitest";
import { ApiError } from "../../api";
import {
  checkNewPassword,
  checkRepeat,
  checkUsername,
  passkeyProblem,
  signInProblem,
  submitProblem,
  usernameRefusal,
} from "./validation";

describe("account checks", () => {
  it("need a username of at most 64 plain characters", () => {
    expect(checkUsername("  ")).toBe("required");
    expect(checkUsername(" ada ")).toBeNull();
    expect(checkUsername("Ada.Lovelace_1815-x")).toBeNull();
    expect(checkUsername("a".repeat(65))).toBe("usernameTooLong");
    // Cyrillic A, a zero-width space, an accent, a space.
    for (const name of ["\u0410da", "Ada\u200b", "José", "a b"]) {
      expect(checkUsername(name)).toBe("usernameCharacters");
    }
    for (const name of [".", "-", "..", ".ada", "ada.", "_ada-"]) {
      expect(checkUsername(name)).toBe("usernameEnds");
    }
    expect(checkUsername("a")).toBeNull();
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
    expect(checkRepeat("", "")).toBe("required");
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

describe("signInProblem", () => {
  it("answers a name no account can have like one nobody has", () => {
    for (const status of [401, 422])
      expect(signInProblem(new ApiError(status, undefined))).toBe(
        "wrongCredentials",
      );
    expect(signInProblem(new ApiError(429, undefined))).toBe("throttled");
  });
});

describe("usernameRefusal", () => {
  const refused = (problem: object) =>
    usernameRefusal(
      new ApiError(422, { status: 422, title: "", detail: "", ...problem }),
    );

  it("puts the server's username rules on the field", () => {
    const rule = (code: string) =>
      refused({ errors: [{ field: "username", code }] });
    expect(rule("required")).toBe("required");
    expect(rule("too_long")).toBe("usernameTooLong");
    expect(rule("not_allowed_characters")).toBe("usernameCharacters");
    expect(rule("punctuation_at_ends")).toBe("usernameEnds");
  });

  it("says a taken username is taken", () => {
    expect(refused({ status: 409, code: "username_taken" })).toBe(
      "usernameTaken",
    );
  });

  it("leaves anything else to the form", () => {
    expect(refused({ errors: [{ field: "name", code: "too_long" }] })).toBe(
      null,
    );
    expect(usernameRefusal(new ApiError(401, undefined))).toBeNull();
    expect(usernameRefusal(new TypeError("offline"))).toBeNull();
  });
});

describe("passkeyProblem", () => {
  it("tells apart only what the server tells apart", () => {
    expect(passkeyProblem(new ApiError(401, undefined))).toBe("passkeyFailed");
    expect(passkeyProblem(new ApiError(429, undefined))).toBe("throttled");
    const off = { status: 409, title: "", detail: "", code: "passkeys_off" };
    expect(passkeyProblem(new ApiError(409, off as never))).toBe("passkeysOff");
    expect(passkeyProblem(new TypeError("offline"))).toBe("generic");
    expect(passkeyProblem(new DOMException("", "SecurityError"))).toBe(
      "passkeyAddress",
    );
  });
});
