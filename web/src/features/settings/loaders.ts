import { queryClient } from "../../app/queryClient";
import { start } from "../trips/loaders";
import { serverInfoQuery } from "../trips/queries";
import { blockedAirlinesQuery } from "./airlines";
import { notificationsQuery } from "./queries";

export function settingsLoader() {
  start(
    queryClient.query(notificationsQuery),
    queryClient.query(blockedAirlinesQuery),
    queryClient.query(serverInfoQuery),
  );
  return null;
}
