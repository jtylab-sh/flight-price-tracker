import { useMutation, useQueryClient } from "@tanstack/react-query";
import { useRef } from "react";
import { api, unwrap, type Schemas } from "../../api";
import { storeTrip } from "./queries";

/**
 * Adds a trip. Saving again after an answer got lost sends the
 * same key, and the server gives the trip it made; a changed form is another.
 */
export function useCreateTrip() {
  const queryClient = useQueryClient();
  const last = useRef({ trip: "", key: "" });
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
    },
  });
}
