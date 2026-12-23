import {
  mutationOptions,
  queryOptions,
  useMutation,
  useQueryClient,
} from "@tanstack/react-query";
import { ApiError, api, unwrap, type Schemas } from "../../api";

export type ApiKey = Schemas["ApiKey"];

export const apiKeysQuery = queryOptions({
  queryKey: ["apiKeys"],
  queryFn: () => unwrap(api.GET("/api/me/api-keys")),
});

/** Makes a key. Its secret is in the answer only, never in the list. */
export const createApiKey = mutationOptions({
  mutationFn: (body: Schemas["NewApiKey"]) =>
    unwrap(api.POST("/api/me/api-keys", { body })),
  // The secret lives as long as the screen that shows it.
  gcTime: 0,
  onSuccess: (_created, _asked, _before, { client }) => {
    void client.invalidateQueries(apiKeysQuery);
  },
});

/** Why no key was made: the account has all it may have, or anything else. */
export const createProblem = (error: Error) =>
  error instanceof ApiError && error.problem?.code === "too_many_api_keys"
    ? "tooMany"
    : "failed";

/** `onSuccess` is the mutation's: the row's own callbacks go with it. */
export function useRevokeApiKey(id: number, onSuccess: () => void) {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: () =>
      unwrap(api.DELETE("/api/me/api-keys/{id}", { params: { path: { id } } })),
    onSuccess,
    onSettled: () => queryClient.invalidateQueries(apiKeysQuery),
  });
}

/** What Claude Code needs to connect, as the README has it. */
export const claudeCommand = (address: string) =>
  `claude mcp add --transport http --scope user flights ${address} --header "Authorization: Bearer fpt_your-key"`;
