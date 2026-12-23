import { useTranslations } from "use-intl";
import { useFormat } from "../../../../app/i18n/useFormat";
import { ConfirmDialog } from "../../../../ui/ConfirmDialog";
import { Row } from "../../../../ui/Rows";
import { useRevokeApiKey, type ApiKey } from "../../apiKeys";

interface Props {
  item: ApiKey;
  /** The revoked key's id; null as a revoke starts, so that the same words are announced again. */
  setRevoked: (id: number | null) => void;
}

/** One key, without its secret: its name, what it may do, when it was made and last used. */
export function ApiKeyRow({
  item: { id, name, kind, createdAt, lastUsedAt },
  setRevoked,
}: Props) {
  const t = useTranslations("apiKeys");
  const passkeys = useTranslations("passkeys");
  const format = useFormat();
  const revoke = useRevokeApiKey(id, () => {
    setRevoked(id);
  });
  const date = (at: string) => format.date(new Date(at));
  return (
    <Row
      title={name}
      details={[
        t(kind),
        passkeys("addedOn", { date: date(createdAt) }),
        lastUsedAt
          ? passkeys("lastUsed", { date: date(lastUsedAt) })
          : passkeys("neverUsed"),
      ]}
      actions={
        <ConfirmDialog
          label={t("revoke")}
          accessibleLabel={t("revokeLabel", { name })}
          title={t("revokeTitle", { name })}
          body={t("revokeBody")}
          confirmLabel={t("revoke")}
          cancelLabel={passkeys("cancel")}
          isPending={revoke.isPending}
          error={revoke.isError ? t("revokeFailed") : null}
          onConfirm={() => {
            setRevoked(null);
            revoke.mutate();
          }}
        />
      }
    />
  );
}
