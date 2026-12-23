import { useMutation, useQueryClient } from "@tanstack/react-query";
import { useNavigate } from "react-router";
import { api, unwrap, type Schemas } from "../../api";
import { focusPageState } from "../../app/shell/Shell";
import { dropFromList, stopReads, storeTrip, tripKeys } from "./queries";
import { isNotFound } from "./trips";

export const path = (id: number) => ({ params: { path: { id } } });

/** Adds a trip and opens it. */
export function useCreateTrip() {
  const queryClient = useQueryClient();
  const navigate = useNavigate();
  return useMutation({
    mutationFn: (body: Schemas["NewTrip"]) =>
      unwrap(api.POST("/api/trips", { body })),
    onSuccess: (detail) => {
      storeTrip(queryClient, detail);
      void navigate(`/trips/${String(detail.trip.id)}`, {
        replace: true,
        state: focusPageState,
      });
    },
  });
}

/**
 * Options for a mutation of trip `id` that answers with the trip: reads in
 * flight are stopped first, the answer is stored, and a 404 (deleted
 * elsewhere) takes it out of the list and reads it again at once: the open
 * page then shows it is gone, without waiting for the next poll.
 */
export function tripChange(
  queryClient: ReturnType<typeof useQueryClient>,
  id: number,
) {
  return {
    onMutate: () => stopReads(queryClient),
    onSuccess: (detail: Schemas["TripDetail"]) => {
      storeTrip(queryClient, detail);
    },
    onError: (error: Error) => {
      if (!isNotFound(error)) return;
      dropFromList(queryClient, id);
      void queryClient.refetchQueries({ queryKey: tripKeys.detail(id) });
    },
  };
}

/** Changes a trip: an edit, a pause or a resume. */
export function useUpdateTrip(id: number) {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (body: Schemas["TripChanges"]) =>
      unwrap(api.PATCH("/api/trips/{id}", { ...path(id), body })),
    ...tripChange(queryClient, id),
  });
}
