import { afterEach, describe, expect, it } from "vitest";
import { queryClient } from "../../app/queryClient";
import { authStatusQuery } from "../../app/session/authStatus";
import { peopleLoader } from "./loaders";
import { invitesQuery, usersQuery } from "./queries";

function signIn(isAdmin: boolean) {
  const user = { id: 1, username: "ada", isAdmin, locale: "en" } as const;
  queryClient.setQueryData(authStatusQuery.queryKey, {
    setupRequired: false,
    user,
    passkeys: false,
  });
}

const asked = () =>
  [usersQuery, invitesQuery].filter(({ queryKey }) =>
    queryClient.getQueryCache().find({ queryKey }),
  ).length;

afterEach(() => {
  queryClient.clear();
});

describe("peopleLoader", () => {
  it("sends anyone but the admin to Settings and asks for nothing of the admin's", async () => {
    signIn(false);
    const answer = await peopleLoader();
    expect(answer?.headers.get("Location")).toBe("/settings");
    expect(asked()).toBe(0);
  });

  it("starts the admin's reads", async () => {
    signIn(true);
    expect(await peopleLoader()).toBeNull();
    expect(asked()).toBe(2);
  });
});
