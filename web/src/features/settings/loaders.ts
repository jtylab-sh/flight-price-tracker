import { queryClient } from "../../app/queryClient";
import { serverInfoQuery } from "../trips/queries";
import { blockedAirlinesQuery } from "./airlines";
import { notificationsQuery } from "./notifications";

/** Starts the Settings page's reads while its code downloads; a failure shows on the page. */
export function settingsLoader() {
  for (const read of [
    queryClient.query(notificationsQuery),
    queryClient.query(blockedAirlinesQuery),
    queryClient.query(serverInfoQuery),
  ])
    read.catch(() => undefined);
  return null;
}
