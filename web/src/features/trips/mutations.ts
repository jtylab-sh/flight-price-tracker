import { useMutation, useQueryClient } from "@tanstack/react-query";
import { api, unwrap, type Schemas } from "../../api";
import { dropFromList, stopReads, storeTrip, tripKeys } from "./queries";
import { isNotFound } from "./trips";

export const path = (id: number) => ({ params: { path: { id } } });

/** Adds a trip. */
export function useCreateTrip() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (body: Schemas["NewTrip"]) =>
      unwrap(api.POST("/api/trips", { body })),
    onSuccess: (detail) => {
      storeTrip(queryClient, detail);
    },
  });
}

/**
 * Options for a mutation of trip `id` that answers with the trip: reads in
 * flight are stopped first, the answer is stored. After a failure it is read
 * again at once: it may have changed elsewhere, or be gone (404), which also
 * takes it out of the list, and the open page shows it.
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
      if (isNotFound(error)) dropFromList(queryClient, id);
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
