import { useMutation, useQueryClient } from "@tanstack/react-query";
import { useNavigate } from "react-router";
import { api, unwrap, type Schemas } from "../../api";
import { focusPageState } from "../../app/shell/Shell";
import { logger } from "../../lib/logger";
import {
  dropFromList,
  forgetTrip,
  serverInfoQuery,
  stopReads,
  storeTrip,
  tripKeys,
} from "./queries";
import { isNotFound } from "./trips";

const path = (id: number) => ({ params: { path: { id } } });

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
function tripChange(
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

/** Asks for a check as soon as the checker is free. */
export function useCheckNow(id: number) {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: () => unwrap(api.POST("/api/trips/{id}/check", path(id))),
    ...tripChange(queryClient, id),
    onSuccess: (detail: Schemas["TripDetail"]) => {
      storeTrip(queryClient, detail);
      // The check spends source calls: the usage in Settings is out of
      // date. Read again on its next use, once the check has run.
      void queryClient.invalidateQueries({
        queryKey: serverInfoQuery.queryKey,
        refetchType: "none",
      });
    },
  });
}

/** Deletes a trip and goes back to the list; one already gone counts as deleted. */
export function useDeleteTrip(id: number) {
  const queryClient = useQueryClient();
  const navigate = useNavigate();
  const gone = () => {
    void navigate("/trips", { replace: true, state: focusPageState });
    forgetTrip(queryClient, id);
  };
  return useMutation({
    mutationFn: async () => {
      try {
        await unwrap(api.DELETE("/api/trips/{id}", path(id)));
      } catch (error) {
        if (!isNotFound(error)) throw error;
      }
    },
    onMutate: () => stopReads(queryClient),
    onSuccess: gone,
    onError: (error) => {
      logger.warn("trip delete failed", { id, error });
    },
  });
}
