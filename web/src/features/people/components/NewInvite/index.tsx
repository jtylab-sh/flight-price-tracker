import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { useTranslations } from "use-intl";
import type { Schemas } from "../../../../api";
import { useFormat } from "../../../../app/i18n/useFormat";
import { Button } from "../../../../ui/Button";
import { FormError } from "../../../../ui/FormError";
import { Icon } from "../../../../ui/Icon";
import { add, contentCopy } from "../../../../ui/icons";
import { Status } from "../../../../ui/Status";
import { TextField } from "../../../../ui/TextField";
import { useCreateInvite } from "../../mutations";
import { invitesQuery } from "../../queries";
import styles from "./index.module.css";

/**
 * Makes an invite and shows its link this once, with a copy button, until
 * it is used, revoked or followed by a new one. The token goes in the
 * fragment, which browsers never send to a server.
 */
export function NewInvite() {
  const t = useTranslations("people");
  const format = useFormat();
  const create = useCreateInvite();
  const { data: pending } = useQuery(invitesQuery);
  // Not the mutation's own answer: that goes as soon as the next one starts.
  const [made, setMade] = useState<Schemas["NewInvite"] | null>(null);
  const [said, setSaid] = useState<"created" | "copied" | "failed" | null>(
    null,
  );
  const gone = pending && !pending.some(({ id }) => id === made?.id);
  const invite = gone ? null : made;
  const link = invite && `${window.location.origin}/invite#${invite.token}`;
  return (
    <div className={styles.newInvite}>
      <Button
        isPending={create.isPending}
        onPress={() => {
          setSaid(null);
          create.mutate(undefined, {
            onSuccess: (created) => {
              setMade(created);
              setSaid("created");
            },
          });
        }}
      >
        <Icon path={add} />
        {t("createInvite")}
      </Button>
      {create.isError && <FormError>{t("createFailed")}</FormError>}
      {link && (
        <>
          <TextField
            label={t("link")}
            value={link}
            isReadOnly
            description={t("linkHint", {
              date: format.date(new Date(invite.expiresAt), {
                dateStyle: "medium",
                timeStyle: "short",
              }),
            })}
          />
          {/* The clipboard needs a secure context (https or localhost). */}
          {window.isSecureContext && (
            <Button
              variant="tonal"
              onPress={() => {
                navigator.clipboard.writeText(link).then(
                  () => {
                    setSaid("copied");
                  },
                  () => {
                    setSaid("failed");
                  },
                );
              }}
            >
              <Icon path={contentCopy} />
              {t("copyLink")}
            </Button>
          )}
        </>
      )}
      <Status>{link && said && t(said)}</Status>
    </div>
  );
}
