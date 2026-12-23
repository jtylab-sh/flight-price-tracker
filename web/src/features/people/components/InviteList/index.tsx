import { useState } from "react";
import { useTranslations } from "use-intl";
import type { Schemas } from "../../../../api";
import { useFormat } from "../../../../app/i18n/useFormat";
import { Button } from "../../../../ui/Button";
import { FormError } from "../../../../ui/FormError";
import { Row, Rows } from "../../../../ui/Rows";
import { Status } from "../../../../ui/Status";
import { useRevokeInvite } from "../../mutations";

type Invite = Schemas["Invite"];

const DATE_TIME = { dateStyle: "medium", timeStyle: "short" } as const;

interface RowProps {
  invite: Invite;
  /** Null as a revoke starts, so that the same words are announced again. */
  setRevoked: (id: number | null) => void;
}

function InviteRow({ invite, setRevoked }: RowProps) {
  const t = useTranslations("people");
  const format = useFormat();
  const revoke = useRevokeInvite(invite.id, () => {
    setRevoked(invite.id);
  });
  const made = format.date(new Date(invite.createdAt), DATE_TIME);
  return (
    <Row
      title={t("inviteMade", { date: made })}
      details={[
        t("inviteUntil", {
          date: format.date(new Date(invite.expiresAt), DATE_TIME),
        }),
      ]}
      actions={
        <>
          <Button
            variant="text"
            aria-label={t("revokeInvite", { date: made })}
            isPending={revoke.isPending}
            onPress={() => {
              setRevoked(null);
              revoke.mutate();
            }}
          >
            {t("revoke")}
          </Button>
          {revoke.isError && <FormError>{t("revokeFailed")}</FormError>}
        </>
      }
    />
  );
}

/** The invites that can still be used. Their links cannot be shown again. */
export function InviteList({
  invites,
  headingId,
}: {
  invites: readonly Invite[];
  headingId: string;
}) {
  const t = useTranslations("people");
  const [revoked, setRevoked] = useState<number | null>(null);
  return (
    <>
      <Rows
        label={t("pending")}
        headingId={headingId}
        items={invites}
        removed={revoked}
        empty={t("noInvites")}
      >
        {(invite) => (
          <InviteRow key={invite.id} invite={invite} setRevoked={setRevoked} />
        )}
      </Rows>
      <Status>{revoked !== null && t("revoked")}</Status>
    </>
  );
}
