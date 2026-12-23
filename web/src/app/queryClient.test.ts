import {
  focusManager,
  MutationObserver,
  onlineManager,
  QueryObserver,
} from "@tanstack/react-query";
import { describe, expect, it, vi } from "vitest";
import { ApiError } from "../api";
import { queryClient, retryRead } from "./queryClient";
import { authStatusQuery, type User } from "./session/authStatus";

describe("retryRead", () => {
  it("never retries a refusal", () => {
    expect(retryRead(0, new ApiError(404, undefined))).toBe(false);
  });

  it("does not wait again for a server that did not answer", () => {
    expect(retryRead(0, new DOMException("", "TimeoutError"))).toBe(false);
  });

  it("retries failures three times", () => {
    expect(retryRead(0, new ApiError(503, undefined))).toBe(true);
    expect(retryRead(2, new TypeError("offline"))).toBe(true);
    expect(retryRead(3, new TypeError("offline"))).toBe(false);
  });
});

describe("queryClient", () => {
  it("lets a call fail at once offline, and never sends it later", async () => {
    onlineManager.setOnline(false);
    const send = vi.fn(() => Promise.reject(new TypeError("offline")));
    const save = new MutationObserver(queryClient, { mutationFn: send });
    await expect(save.mutate()).rejects.toThrow("offline");
    onlineManager.setOnline(true);
    await queryClient.resumePausedMutations();
    expect(send).toHaveBeenCalledOnce();
  });

  it("reads for a page only while someone is signed in", async () => {
    const queryFn = vi.fn(() => Promise.resolve("read"));
    const comeBack = async () => {
      focusManager.setFocused(false);
      focusManager.setFocused(true);
      await new Promise((resolve) => setTimeout(resolve, 20));
      return queryFn.mock.calls.length;
    };
    const signedIn = (user: User | null) =>
      queryClient.setQueryData(authStatusQuery.queryKey, {
        setupRequired: false,
        passkeys: true,
        user,
      });
    const page = { queryKey: ["page"], queryFn, initialData: "old" };
    queryClient.mount();
    signedIn({ id: 1, username: "ada", isAdmin: true, locale: "en" });
    const leave = new QueryObserver(queryClient, page).subscribe(vi.fn());
    const before = await comeBack();
    expect(await comeBack()).toBe(before + 1);
    signedIn(null);
    expect(await comeBack()).toBe(before + 1);
    // As when the account's answers are dropped, or a part of it arrives.
    queryClient.removeQueries({ queryKey: page.queryKey });
    const part = new QueryObserver(queryClient, {
      ...page,
      queryKey: ["part"],
    });
    const leavePart = part.subscribe(vi.fn());
    expect(await comeBack()).toBe(before + 1);
    leavePart();
    leave();
    queryClient.unmount();
  });
});
