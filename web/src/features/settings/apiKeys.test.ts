import { MutationObserver } from "@tanstack/react-query";
import { afterEach, describe, expect, it, vi } from "vitest";
import { ApiError, api } from "../../api";
import { queryClient } from "../../app/queryClient";
import {
  afterRevoke,
  apiKeysQuery,
  claudeCommand,
  createApiKey,
  createProblem,
  mcpAddress,
  type ApiKey,
  type Making,
} from "./apiKeys";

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
    const screen = new MutationObserver(queryClient, createApiKey(vi.fn()));
    const leave = screen.subscribe(() => undefined);
    const made = await screen.mutate({ name: "Claude", kind: "read" });
    expect(made.key).toBe("fpt_secret");
    await vi.waitFor(() => {
      expect(queryClient.getQueryState(apiKeysQuery.queryKey)).toMatchObject({
        isInvalidated: true,
        data: [{ id: 1 }],
      });
    });
    const listed = queryClient.getQueryData(apiKeysQuery.queryKey);
    expect(JSON.stringify(listed)).not.toContain("fpt_secret");

    screen.reset();
    expect(screen.getCurrentResult().data).toBeUndefined();
    await vi.waitFor(() => {
      expect(queryClient.getMutationCache().getAll()).toEqual([]);
    });
    leave();
  });

  it("lists a key once that the list had before the answer came", async () => {
    vi.spyOn(api, "POST").mockResolvedValue({
      data: { id: 1, key: "fpt_secret" },
      response: new Response(null, { status: 201 }),
    });
    queryClient.setQueryData(apiKeysQuery.queryKey, [
      { id: 1 },
      { id: 2 },
    ] as ApiKey[]);
    const screen = new MutationObserver(queryClient, createApiKey(vi.fn()));
    await screen.mutate({ name: "Claude", kind: "read" });
    const listed = queryClient.getQueryData(apiKeysQuery.queryKey);
    expect(listed?.map(({ id }) => id)).toEqual([2, 1]);
  });

  it("reads the list again after a lost answer: the key may exist", async () => {
    vi.spyOn(api, "POST").mockRejectedValue(new TypeError("connection lost"));
    queryClient.setQueryData(apiKeysQuery.queryKey, []);
    const screen = new MutationObserver(queryClient, createApiKey(vi.fn()));
    await expect(
      screen.mutate({ name: "Claude", kind: "read" }),
    ).rejects.toThrow("connection lost");
    await vi.waitFor(() => {
      expect(queryClient.getQueryState(apiKeysQuery.queryKey)).toMatchObject({
        isInvalidated: true,
      });
    });
  });
});

describe("a session that ended", () => {
  it("refuses a key, and the list is not asked for again", async () => {
    vi.spyOn(api, "POST").mockResolvedValue({
      error: undefined,
      response: new Response(null, { status: 401 }),
    });
    queryClient.setQueryData(apiKeysQuery.queryKey, []);
    const screen = new MutationObserver(queryClient, createApiKey(vi.fn()));
    await expect(
      screen.mutate({ name: "Claude", kind: "read" }),
    ).rejects.toThrow("401");
    expect(queryClient.getQueryState(apiKeysQuery.queryKey)).toMatchObject({
      isInvalidated: false,
    });
  });
});

describe("afterRevoke", () => {
  const key = (id: number, name: string) => ({ id, name }) as ApiKey;
  const making = (why: "tooMany" | "unanswered", after = 0): Making => ({
    name: "Claude",
    allowed: [],
    isSent: false,
    made: 5,
    problem: { why, name: "Claude", after },
  });

  it("keeps the word about a lost key until that key is revoked", () => {
    const old = key(7, "Claude");
    const lost = key(8, "Claude");
    const other = key(9, "Other");
    const left = (gone: ApiKey, keys: ApiKey[], after = 7) => {
      const now = making("unanswered", after);
      return afterRevoke(now, gone, keys).problem;
    };
    expect(left(other, [old, lost, other])).not.toBeNull();
    // The list could not be read again: it does not have the lost key.
    expect(left(old, [old])).not.toBeNull();
    expect(left(lost, [old, lost])).toBeNull();
    // Made before the list had come: either may be the lost one.
    expect(left(old, [old, lost], 0)).not.toBeNull();
  });

  it("has room for a key again, and forgets the one that went", () => {
    const old = key(1, "Old");
    const made = key(5, "New");
    const full = making("tooMany");
    expect(afterRevoke(full, old, [old, made]).problem).toBeNull();
    expect(afterRevoke(full, old, [old, made]).made).toBe(5);
    expect(afterRevoke(full, made, [old, made]).made).toBeNull();
  });
});

describe("what an agent needs", () => {
  const origin = "http://192.168.1.5:8080";

  it("is the public address, or where the app is open without one", () => {
    const mcpUrl = "https://flights.example.com/api/mcp";
    expect(mcpAddress({ mcpUrl }, origin)).toBe(mcpUrl);
    expect(mcpAddress({ mcpUrl: null }, origin)).toBe(`${origin}/api/mcp`);
    expect(mcpAddress(undefined, origin)).toBe(`${origin}/api/mcp`);
  });

  it("is a command as the README has it, never with a real key", () => {
    expect(claudeCommand("https://flights.example.com/api/mcp")).toBe(
      'claude mcp add --transport http --scope user flights https://flights.example.com/api/mcp --header "Authorization: Bearer fpt_your-key"',
    );
  });
});

describe("createProblem", () => {
  it("tells one key too many and a lost answer from any other failure", () => {
    const refused = (code?: string) =>
      new ApiError(409, { status: 409, title: "", detail: "", code } as never);
    expect(createProblem(refused("too_many_api_keys"))).toBe("tooMany");
    expect(createProblem(refused())).toBe("failed");
    expect(createProblem(new TypeError("offline"))).toBe("unanswered");
  });
});
