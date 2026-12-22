import { describe, expect, it } from "vitest";
import { ApiError, unwrap } from ".";

const answer = (status: number, body: unknown, headers?: HeadersInit) =>
  Promise.resolve({
    data: status < 300 ? body : undefined,
    error: status < 300 ? undefined : body,
    response: new Response(null, { status, headers }),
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
