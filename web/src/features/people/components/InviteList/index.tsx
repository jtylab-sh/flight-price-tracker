import { useState } from "react";
import { useTranslations } from "use-intl";
import { isNotFound, type Schemas } from "../../../../api";
import { useFormat } from "../../../../app/i18n/useFormat";
import { Button } from "../../../../ui/Button";
import { FormError } from "../../../../ui/FormError";
import { Row, Rows } from "../../../../ui/Rows";
import { Status } from "../../../../ui/Status";
import { useRevokeInvite, type InviteEnd } from "../../mutations";

type Invite = Schemas["Invite"];

const DATE_TIME = { dateStyle: "medium", timeStyle: "short" } as const;

/** The invite the person ended last, and how it went. */
interface Ended {
  id: number;
  how: InviteEnd;
}

interface RowProps {
  invite: Invite;
  /** Null as a revoke starts, so that the same words are announced again. */
  setEnded: (ended: Ended | null) => void;
}

function InviteRow({ invite, setEnded }: RowProps) {
  const t = useTranslations("people");
  const format = useFormat();
  const revoke = useRevokeInvite(invite.id, (how) => {
    setEnded({ id: invite.id, how });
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
              setEnded(null);
              revoke.mutate();
            }}
          >
            {t("revoke")}
          </Button>
          {revoke.isError && !isNotFound(revoke.error) && (
            <FormError>{t("revokeFailed")}</FormError>
          )}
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
  const [ended, setEnded] = useState<Ended | null>(null);
  return (
    <>
      <Rows
        label={t("pending")}
        headingId={headingId}
        items={invites}
        removed={ended?.id ?? null}
        empty={t("noInvites")}
      >
        {(invite) => (
          <InviteRow key={invite.id} invite={invite} setEnded={setEnded} />
        )}
      </Rows>
      <Status>{ended && t(ended.how)}</Status>
    </>
  );
}
