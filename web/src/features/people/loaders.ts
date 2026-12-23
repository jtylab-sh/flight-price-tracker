import { redirect } from "react-router";
import { queryClient } from "../../app/queryClient";
import { authStatusQuery } from "../../app/session/authStatus";
import { start } from "../trips/loaders";
import { invitesQuery, usersQuery } from "./queries";

/** Only the admin manages people; anyone else lands on Settings. */
export async function peopleLoader() {
  const status = await queryClient.query(authStatusQuery);
  if (!status.user?.isAdmin) return redirect("/settings");
  start(queryClient.query(usersQuery), queryClient.query(invitesQuery));
  return null;
}
