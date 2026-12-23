import { afterEach, describe, expect, it, vi } from "vitest";
import { api, ApiError, isUnanswered, unwrap } from ".";

const answer = (status: number, body: unknown, headers?: HeadersInit) =>
  Promise.resolve({
    data: status < 300 ? body : undefined,
    error: status < 300 ? undefined : body,
    response: new Response(null, { status, headers }),
  });

describe("api", () => {
  afterEach(() => {
    vi.unstubAllGlobals();
    vi.restoreAllMocks();
  });

  it("gives up on a server that never answers", async () => {
    const limit = new AbortController();
    const timeout = vi
      .spyOn(AbortSignal, "timeout")
      .mockReturnValue(limit.signal);
    vi.stubGlobal(
      "fetch",
      (_: Request, { signal }: { signal: AbortSignal }) =>
        new Promise((_, reject) => {
          signal.addEventListener("abort", () => {
            reject(signal.reason as Error);
          });
        }),
    );
    const read = unwrap(api.GET("/api/trips", { baseUrl: "http://localhost" }));
    limit.abort(new DOMException("", "TimeoutError"));
    await expect(read).rejects.toMatchObject({ name: "TimeoutError" });
    // Longer than Explore's source may take on the server.
    expect(timeout.mock.calls[0]?.[0]).toBeGreaterThan(20_000);
  });
});

describe("isUnanswered", () => {
  it("is anything but the server's own word", () => {
    const problem = { title: "", status: 409, detail: "" };
    expect(isUnanswered(new TypeError("Failed to fetch"))).toBe(true);
    expect(isUnanswered(new ApiError(504, undefined))).toBe(true);
    expect(isUnanswered(new ApiError(409, problem))).toBe(false);
  });
});

describe("unwrap", () => {
  it("returns the data of a success", async () => {
    await expect(unwrap(answer(200, { id: 1 }))).resolves.toEqual({ id: 1 });
  });

  it("turns a problem into a typed error", async () => {
    const problem = { title: "Unauthorized", status: 401, detail: "sign in" };
    const error = await unwrap(answer(401, problem)).catch((e: unknown) => e);
    expect(error).toBeInstanceOf(ApiError);
    expect(error).toMatchObject({ status: 401, problem, message: "sign in" });
  });

  it("keeps the status when the body is not a problem", async () => {
    const error = await unwrap(answer(502, "Bad Gateway")).catch(
      (e: unknown) => e,
    );
    expect(error).toMatchObject({ status: 502, problem: undefined });
  });

  it("reads how long to wait from Retry-After", async () => {
    const problem = { title: "Too Many Requests", status: 429, detail: "wait" };
    const later = await unwrap(
      answer(429, problem, { "Retry-After": "1800" }),
    ).catch((e: unknown) => e);
    expect(later).toMatchObject({ retryAfter: 1800 });
    const now = await unwrap(answer(429, problem)).catch((e: unknown) => e);
    expect(now).toMatchObject({ retryAfter: null });
  });
});
