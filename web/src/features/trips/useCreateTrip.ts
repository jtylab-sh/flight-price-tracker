import { useMutation, useQueryClient } from "@tanstack/react-query";
import { useRef } from "react";
import { useNavigate } from "react-router";
import { api, unwrap, type Schemas } from "../../api";
import { focusPageState } from "../../app/shell/Shell";
import { storeTrip } from "./queries";

/**
 * Adds a trip and opens it. Saving again after an answer got lost sends the
 * same key, and the server gives the trip it made; a changed form is another.
 */
export function useCreateTrip() {
  const queryClient = useQueryClient();
  const last = useRef({ trip: "", key: "" });
  const navigate = useNavigate();
  return useMutation({
    mutationFn: (body: Schemas["NewTrip"]) => {
      const trip = JSON.stringify(body);
      if (trip !== last.current.trip)
        last.current = { trip, key: String(Math.random()) };
      const header = { "Idempotency-Key": last.current.key };
      return unwrap(api.POST("/api/trips", { body, params: { header } }));
    },
    onSuccess: (detail) => {
      storeTrip(queryClient, detail);
      void navigate(`/trips/${String(detail.trip.id)}`, {
        replace: true,
        state: focusPageState,
      });
    },
  });
}
