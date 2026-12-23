import { MutationObserver } from "@tanstack/react-query";
import { afterEach, describe, expect, it, vi } from "vitest";
import { ApiError, api } from "../../api";
import { queryClient } from "../../app/queryClient";
import { apiKeysQuery, createApiKey, createProblem } from "./apiKeys";

afterEach(() => {
  vi.restoreAllMocks();
  queryClient.clear();
});

describe("createApiKey", () => {
  it("leaves the secret nowhere once the screen lets go of the answer", async () => {
    vi.spyOn(api, "POST").mockResolvedValue({
      data: { id: 1, key: "fpt_secret" },
      response: new Response(null, { status: 201 }),
    });
    queryClient.setQueryData(apiKeysQuery.queryKey, []);
    const screen = new MutationObserver(queryClient, createApiKey);
    const leave = screen.subscribe(() => undefined);
    const made = await screen.mutate({ name: "Claude", kind: "read" });
    expect(made.key).toBe("fpt_secret");
    expect(queryClient.getQueryState(apiKeysQuery.queryKey)).toMatchObject({
      isInvalidated: true,
      data: [],
    });

    screen.reset();
    expect(screen.getCurrentResult().data).toBeUndefined();
    await vi.waitFor(() => {
      expect(queryClient.getMutationCache().getAll()).toEqual([]);
    });
    leave();
  });
});

describe("createProblem", () => {
  it("tells one key too many from any other failure", () => {
    const refused = (code?: string) =>
      new ApiError(409, { status: 409, title: "", detail: "", code } as never);
    expect(createProblem(refused("too_many_api_keys"))).toBe("tooMany");
    expect(createProblem(refused())).toBe("failed");
    expect(createProblem(new TypeError("offline"))).toBe("failed");
  });
});
