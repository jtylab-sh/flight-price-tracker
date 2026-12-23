import { replace, type LoaderFunctionArgs } from "react-router";
import { queryClient } from "../../app/queryClient";
import { authStatusQuery } from "../../app/session/authStatus";
import { guard } from "../../app/session/guard";

export const INVITE_PATH = "/invite";

// The invite's secret, once read from the link. Only in memory: a reload
// loses it, and the link has to be opened again.
let heldToken: string | null = null;

/** After the account is made: the invite is used up. */
export function forgetInviteToken(): void {
  heldToken = null;
}

/**
 * The invite link is `/invite#<token>`. Before anything else, signed in or
 * not, the token moves from the fragment into memory and out of the address
 * and the history entry, and the bare address loads. Then someone signed in
 * is asked what to do with the invite, and others get the form.
 */
export async function inviteLoader(args: LoaderFunctionArgs) {
  const fromLink = window.location.hash.slice(1);
  if (fromLink) {
    heldToken = fromLink;
    window.history.replaceState(window.history.state, "", INVITE_PATH);
    return replace(INVITE_PATH);
  }
  const { user } = await queryClient.query(authStatusQuery);
  if (user && heldToken) return { token: heldToken, signedInAs: user.username };
  return (
    (await guard("sign-in")(args)) ?? { token: heldToken, signedInAs: null }
  );
}
