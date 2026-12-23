import { QueryClient } from "@tanstack/react-query";
import { describe, expect, it } from "vitest";
import { authStatusQuery, leaveAccount } from "./authStatus";

describe("leaveAccount", () => {
  it("drops the account's answers only after its pages are gone", async () => {
    const client = new QueryClient();
    const user = {
      id: 1,
      username: "ada",
      isAdmin: true,
      locale: "en",
    } as const;
    const status = { setupRequired: false, user, passkeys: true };
    client.setQueryData(authStatusQuery.queryKey, status);
    client.setQueryData(["trips"], ["hers"]);
    await leaveAccount(client, async () => {
      await Promise.resolve();
      // The guards must already see nobody signed in, or they send her back.
      expect(client.getQueryData(authStatusQuery.queryKey)?.user).toBeNull();
      expect(client.getQueryData(["trips"])).toEqual(["hers"]);
    });
    expect(client.getQueryData(["trips"])).toBeUndefined();
    expect(client.getQueryData(authStatusQuery.queryKey)).toEqual({
      ...status,
      user: null,
    });
  });
});
