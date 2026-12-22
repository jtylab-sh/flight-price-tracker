import { queryClient } from "../../app/queryClient";
import { airportsQuery } from "../airports/useAirports";
import { start } from "../trips/loaders";
import { serverInfoQuery, tripsQuery } from "../trips/queries";

/**
 * What Explore's search starts from: the server's limits and currency, the
 * latest trip's airports, and the airports to name and place destinations.
 */
export function exploreLoader() {
  start(
    queryClient.query(serverInfoQuery),
    queryClient.query(tripsQuery),
    queryClient.query(airportsQuery),
  );
  return null;
}
