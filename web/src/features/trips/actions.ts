import { useMutation, useQueryClient } from "@tanstack/react-query";
import { useNavigate } from "react-router";
import { api, unwrap, type Schemas } from "../../api";
import { focusPageState } from "../../app/shell/Shell";
import { logger } from "../../lib/logger";
import { path, tripChange } from "./mutations";
import { forgetTrip, serverInfoQuery, stopReads, storeTrip } from "./queries";
import { isNotFound } from "./trips";

// What only the trip page does, apart from the changes the form saves: the
// form's pages do not download it.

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
