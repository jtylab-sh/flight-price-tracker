import { useTranslations } from "use-intl";
import { useFormat } from "../../../../app/i18n/useFormat";
import { ConfirmDialog } from "../../../../ui/ConfirmDialog";
import { Row } from "../../../../ui/Rows";
import { useRevokeApiKey, type ApiKey } from "../../apiKeys";

interface Props {
  item: ApiKey;
  /** Null as a revoke starts, so that the same words are announced again. */
  onChange: (change: "revoked" | null) => void;
}

/** One key, without its secret: its name, what it may do, when it was made and last used. */
export function ApiKeyRow({
  item: { id, name, kind, createdAt, lastUsedAt },
  onChange,
}: Props) {
  const t = useTranslations("apiKeys");
  const passkeys = useTranslations("passkeys");
  const format = useFormat();
  const revoke = useRevokeApiKey(id, () => {
    onChange("revoked");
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
            onChange(null);
            revoke.mutate();
          }}
        />
      }
    />
  );
}
