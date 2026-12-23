import { useEffect } from "react";
import { useLoaderData, useLocation, useRevalidator } from "react-router";
import { InviteForm } from "../../components/InviteForm";
import { InviteMessage } from "../../components/InviteMessage";
import { InviteSignedIn } from "../../components/InviteSignedIn";
import type { inviteLoader } from "../../invite";

/** Opened from an invite link. */
export function InvitePage() {
  const { token, signedInAs } = useLoaderData<typeof inviteLoader>();
  const { hash } = useLocation();
  const { revalidate } = useRevalidator();
  // Another invite link opened in this tab changes only the fragment, and
  // the router runs no loader for that by itself.
  useEffect(() => {
    if (hash) void revalidate();
  }, [hash, revalidate]);
  if (!token) return <InviteMessage reason="noToken" />;
  if (signedInAs) return <InviteSignedIn username={signedInAs} token={token} />;
  // By token, so a new link starts over instead of showing the old refusal.
  return <InviteForm key={token} token={token} />;
}
