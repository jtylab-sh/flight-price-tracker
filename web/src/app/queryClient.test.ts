import { describe, expect, it } from "vitest";
import { ApiError } from "../api";
import { retryRead } from "./queryClient";

describe("retryRead", () => {
  it("never retries a refusal", () => {
    expect(retryRead(0, new ApiError(404, undefined))).toBe(false);
  });

  it("retries failures three times", () => {
    expect(retryRead(0, new ApiError(503, undefined))).toBe(true);
    expect(retryRead(2, new TypeError("offline"))).toBe(true);
    expect(retryRead(3, new TypeError("offline"))).toBe(false);
  });
});
