import { describe, expect, it } from "vitest";
import { endsSession } from "./expiry";

describe("endsSession", () => {
  it("is a 401 anywhere but sign-in, setup and invites", () => {
    expect(endsSession(401, "/api/me")).toBe(true);
    expect(endsSession(401, "/api/auth/login")).toBe(false);
    expect(endsSession(401, "/api/auth/setup")).toBe(false);
    expect(endsSession(401, "/api/auth/accept-invite")).toBe(false);
    expect(endsSession(401, "/api/auth/passkey")).toBe(false);
    expect(endsSession(403, "/api/me")).toBe(false);
  });
});
