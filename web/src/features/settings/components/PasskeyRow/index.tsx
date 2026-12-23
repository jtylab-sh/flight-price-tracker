import { useEffect, useRef, useState } from "react";
import { useTranslations } from "use-intl";
import { useFormat } from "../../../../app/i18n/useFormat";
import { Button } from "../../../../ui/Button";
import { ConfirmDialog } from "../../../../ui/ConfirmDialog";
import { Form } from "../../../../ui/Form";
import { FormError } from "../../../../ui/FormError";
import { Row } from "../../../../ui/Rows";
import { TextField } from "../../../../ui/TextField";
import { formText } from "../../../auth/validation";
import {
  useRemovePasskey,
  useRenamePasskey,
  type Passkey,
} from "../../passkeys";
import { usePasskeyNameText } from "../../usePasskeyNameText";
import styles from "./index.module.css";

interface Props {
  item: Passkey;
  /** What just happened to the passkey; null when a new change starts. */
  onChange: (change: "renamed" | "removed" | null) => void;
}

function RenameForm({
  item,
  onChange,
  onDone,
}: Props & { onDone: () => void }) {
  const t = useTranslations("passkeys");
  const nameText = usePasskeyNameText();
  const rename = useRenamePasskey(item.id);
  // The Rename button is gone: its field takes the focus.
  const input = useRef<HTMLInputElement>(null);
  useEffect(() => {
    input.current?.focus();
  }, []);
  return (
    <li className={styles.rename}>
      <Form
        onSubmit={(event) => {
          event.preventDefault();
          const name = formText(new FormData(event.currentTarget), "name");
          onChange(null);
          rename.mutate(name.trim(), {
            onSuccess: () => {
              onChange("renamed");
              onDone();
            },
          });
        }}
      >
        <TextField
          name="name"
          label={t("name")}
          defaultValue={item.name}
          isRequired
          inputRef={input}
          validate={nameText}
        />
        {rename.isError && <FormError>{t("renameFailed")}</FormError>}
        <div className={styles.actions}>
          <Button variant="text" onPress={onDone}>
            {t("cancel")}
          </Button>
          <Button type="submit" isPending={rename.isPending}>
            {t("save")}
          </Button>
        </div>
      </Form>
    </li>
  );
}

/** One passkey: its name, when it was added and last used, rename and remove. */
export function PasskeyRow({ item, onChange }: Props) {
  const t = useTranslations("passkeys");
  const format = useFormat();
  const remove = useRemovePasskey(item.id, () => {
    onChange("removed");
  });
  const [renaming, setRenaming] = useState(false);
  // The rename form goes with the focus: back to the button that opened it.
  const renameButton = useRef<HTMLButtonElement>(null);
  const wasRenaming = useRef(false);
  useEffect(() => {
    if (wasRenaming.current && !renaming) renameButton.current?.focus();
    wasRenaming.current = renaming;
  }, [renaming]);
  if (renaming)
    return (
      <RenameForm
        item={item}
        onChange={onChange}
        onDone={() => {
          setRenaming(false);
        }}
      />
    );
  const date = (at: string) => format.date(new Date(at));
  return (
    <Row
      title={item.name}
      details={[
        t("addedOn", { date: date(item.createdAt) }),
        item.lastUsedAt
          ? t("lastUsed", { date: date(item.lastUsedAt) })
          : t("neverUsed"),
      ]}
      actions={
        <>
          <Button
            ref={renameButton}
            variant="text"
            aria-label={t("renameLabel", { name: item.name })}
            onPress={() => {
              setRenaming(true);
            }}
          >
            {t("rename")}
          </Button>
          <ConfirmDialog
            label={t("remove")}
            accessibleLabel={t("removeLabel", { name: item.name })}
            title={t("removeTitle", { name: item.name })}
            body={t("removeBody")}
            confirmLabel={t("remove")}
            cancelLabel={t("cancel")}
            isPending={remove.isPending}
            error={remove.isError ? t("removeFailed") : null}
            onConfirm={() => {
              onChange(null);
              remove.mutate();
            }}
          />
        </>
      }
    />
  );
}
