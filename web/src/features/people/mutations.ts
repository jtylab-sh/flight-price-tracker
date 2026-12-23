import { useMutation, useQueryClient } from "@tanstack/react-query";
import { api, unwrap } from "../../api";
import { isNotFound } from "../trips/trips";
import { invitesQuery, usersQuery } from "./queries";

const path = (id: number) => ({ params: { path: { id } } });

// A removed row is gone before its own callbacks would run, so what to do
// after a removal is the mutation's.

/** Removes an account and everything of it. */
export function useRemoveUser(id: number, onSuccess: () => void) {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: () => unwrap(api.DELETE("/api/users/{id}", path(id))),
    onSuccess,
    onSettled: () => queryClient.invalidateQueries(usersQuery),
  });
}

/** A new invite; its token is in the answer only, never stored. */
export function useCreateInvite() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: () => unwrap(api.POST("/api/invites")),
    // The token lives as long as the screen that shows it.
    gcTime: 0,
    onSuccess: ({ id, createdAt, expiresAt }) => {
      // Listed at once: an invite missing from the list is one that is gone.
      queryClient.setQueryData(
        invitesQuery.queryKey,
        (pending) => pending && [...pending, { id, createdAt, expiresAt }],
      );
      return queryClient.invalidateQueries(invitesQuery);
    },
  });
}

/** How a revoked invite went: here, or before that (used, revoked, expired). */
export type InviteEnd = "revoked" | "alreadyGone";

export function useRevokeInvite(id: number, onEnd: (end: InviteEnd) => void) {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: () => unwrap(api.DELETE("/api/invites/{id}", path(id))),
    onSuccess: () => {
      onEnd("revoked");
    },
    onError: (error) => {
      if (isNotFound(error)) onEnd("alreadyGone");
    },
    onSettled: () => queryClient.invalidateQueries(invitesQuery),
  });
}
