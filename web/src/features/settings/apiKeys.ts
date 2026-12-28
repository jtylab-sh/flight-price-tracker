import {
  mutationOptions,
  queryOptions,
  useMutation,
  useQueryClient,
  type QueryClient,
} from "@tanstack/react-query";
import {
  ApiError,
  api,
  isNotFound,
  isUnanswered,
  unwrap,
  type Schemas,
} from "../../api";

export type ApiKey = Schemas["ApiKey"];

/** What just happened in the section, a key of its texts. */
export type Said = "created" | "copied" | "failed" | "revoked" | null;

export const apiKeysQuery = queryOptions({
  queryKey: ["apiKeys"],
  queryFn: () => unwrap(api.GET("/api/me/api-keys")),
  // Also when the clock was set back, and the list looks newer than now.
  refetchOnWindowFocus: "always",
});

/**
 * Reads the list again however a change ended: after a lost answer a key may
 * exist, and is there to revoke. Not once the session is gone: signing in
 * again reads everything.
 */
const readAgain = async (client: QueryClient, error: Error | null) => {
  if (error instanceof ApiError && error.status === 401) return;
  // The first read, still on its way, would not be asked again.
  await client.cancelQueries(apiKeysQuery);
  await client.invalidateQueries(apiKeysQuery);
};

/** Finds a key being made. */
export const CREATING = { mutationKey: ["createApiKey"] };

/**
 * Makes a key. Its secret is in the answer only, never in the list. `onMade`
 * is the mutation's: a page hidden behind sign-in misses the callbacks of
 * `mutate`, and the key would be lost.
 */
export const createApiKey = (
  onMade: (created: Schemas["CreatedApiKey"]) => void,
) =>
  mutationOptions({
    ...CREATING,
    mutationFn: (body: Schemas["NewApiKey"]) =>
      unwrap(api.POST("/api/me/api-keys", { body })),
    gcTime: 0,
    // The newest key known before this one, for `Making`.
    onMutate: (_asked, { client }) =>
      Math.max(
        0,
        ...(client.getQueryData(apiKeysQuery.queryKey) ?? []).map(
          ({ id }) => id,
        ),
      ),
    onSuccess: async (created, _asked, _before, { client }) => {
      const { id, name, kind, createdAt, lastUsedAt } = created;
      // A read that started before the key was made would hide it.
      await client.cancelQueries(apiKeysQuery);
      // Listed at once: a key missing from the list is one that is gone.
      client.setQueryData(
        apiKeysQuery.queryKey,
        (keys) =>
          keys && [
            // Read again meanwhile, the list may have it already.
            ...keys.filter((key) => key.id !== id),
            { id, name, kind, createdAt, lastUsedAt },
          ],
      );
      onMade(created);
    },
    onSettled: (_created, error, _asked, _before, { client }) => {
      void readAgain(client, error);
    },
  });

/**
 * Why no key is shown: the account has all it may have, the answer was lost
 * and the key may exist, or anything else.
 */
export const createProblem = (error: Error) =>
  error instanceof ApiError && error.problem?.code === "too_many_api_keys"
    ? "tooMany"
    : isUnanswered(error)
      ? "unanswered"
      : "failed";

/** What the page keeps of making keys, also when the session ends: no secret. */
export interface Making {
  name: string;
  /** Every key reads; the box is for more. */
  allowed: "change"[];
  /**
   * A key is on its way. Not `useIsMutating`, which keeps the answers it saw,
   * secrets too.
   */
  isSent: boolean;
  /** The id of the key made last, until the person is done with it. */
  made: number | null;
  problem: {
    why: ReturnType<typeof createProblem>;
    name: string;
    /** The newest key the page knew: one that was made after all is newer. */
    after: number;
  } | null;
}

/** What is left to say once `key`, one of `keys`, is revoked. */
export function afterRevoke(
  making: Making,
  key: ApiKey,
  keys: ApiKey[],
): Making {
  const { made, problem } = making;
  const maybeLost = keys.filter(
    ({ id, name }) => name === problem?.name && id > problem.after,
  );
  const isOver =
    problem?.why === "tooMany" ||
    (problem?.why === "unanswered" &&
      maybeLost.length === 1 &&
      maybeLost[0]?.id === key.id);
  return {
    ...making,
    made: made === key.id ? null : made,
    problem: isOver ? null : problem,
  };
}

/** `onSuccess` is the mutation's: the row's own callbacks go with it. */
export function useRevokeApiKey(id: number, onSuccess: () => void) {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: async () => {
      try {
        const params = { path: { id } };
        await unwrap(api.DELETE("/api/me/api-keys/{id}", { params }));
      } catch (error) {
        // Revoked elsewhere meanwhile: gone, as asked.
        if (!isNotFound(error)) throw error;
      }
    },
    onSuccess,
    onSettled: (_revoked, error) => readAgain(queryClient, error),
  });
}

/** Where agents connect: without a public address, where the app is open. */
export const mcpAddress = (
  server: Pick<Schemas["ServerInfo"], "mcpUrl"> | undefined,
  origin: string,
) => server?.mcpUrl ?? `${origin}/api/mcp`;

/** What Claude Code needs to connect, as the README has it. */
export const claudeCommand = (address: string) =>
  `claude mcp add --transport http --scope user flights ${address} --header "Authorization: Bearer fpt_your-key"`;
