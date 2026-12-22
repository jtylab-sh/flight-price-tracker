import { queryClient } from "../../app/queryClient";
import { notificationsQuery } from "./notifications";

/** Starts the Settings page's read while its code downloads; a failure shows on the page. */
export function settingsLoader() {
  void queryClient.query(notificationsQuery).catch(() => undefined);
  return null;
}
