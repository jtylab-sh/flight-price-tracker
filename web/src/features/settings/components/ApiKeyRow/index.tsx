import { useTranslations } from "use-intl";
import { ConfirmDialog } from "../../../../ui/ConfirmDialog";
import { Row } from "../../../../ui/Rows";
import { useRevokeApiKey, type ApiKey } from "../../apiKeys";
import { useDateTexts } from "../../useDateTexts";

interface Props {
  item: ApiKey;
  /** Null as a revoke starts, so that the same words are announced again. */
  onChange: (change: "revoked" | null) => void;
}

/** One key, without its secret: its name, what it may do, when it was made and last used. */
export function ApiKeyRow({ item, onChange }: Props) {
  const { id, name, kind } = item;
  const t = useTranslations("apiKeys");
  const passkeys = useTranslations("passkeys");
  const dates = useDateTexts(item);
  const revoke = useRevokeApiKey(id, () => {
    onChange("revoked");
  });
  return (
    <Row
      title={name}
      details={[t(kind), ...dates]}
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
