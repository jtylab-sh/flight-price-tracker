import { useState } from "react";
import { useTranslations } from "use-intl";
import { Button } from "../../../../ui/Button";
import { Form } from "../../../../ui/Form";
import { FormError } from "../../../../ui/FormError";
import { Icon } from "../../../../ui/Icon";
import { passkey } from "../../../../ui/icons";
import { Status } from "../../../../ui/Status";
import { TextField } from "../../../../ui/TextField";
import { addProblem, useAddPasskey } from "../../passkeys";
import { usePasskeyNameText } from "../../usePasskeyNameText";
import styles from "./index.module.css";

interface Props {
  /** What just happened to the passkeys; null when a new change starts. */
  onChange: (change: "added" | null) => void;
}

/** A name, then the browser's prompt to make the passkey. A closed prompt is no error. */
export function AddPasskey({ onChange }: Props) {
  const t = useTranslations("passkeys");
  const nameText = usePasskeyNameText();
  const add = useAddPasskey();
  const [name, setName] = useState("");
  return (
    <Form
      onSubmit={(event) => {
        event.preventDefault();
        onChange(null);
        add.mutate(name.trim(), {
          onSuccess: (added) => {
            if (!added) return;
            setName("");
            onChange("added");
          },
        });
      }}
    >
      <div className={styles.row}>
        <TextField
          label={t("name")}
          description={t("nameHint")}
          isRequired
          value={name}
          onChange={setName}
          validate={nameText}
        />
        <Button type="submit" variant="tonal" isPending={add.isPending}>
          <Icon path={passkey} />
          {t("add")}
        </Button>
      </div>
      <Status>{add.isPending && t("waiting")}</Status>
      {add.isError && (
        <FormError>{t(`problems.${addProblem(add.error)}`)}</FormError>
      )}
    </Form>
  );
}
