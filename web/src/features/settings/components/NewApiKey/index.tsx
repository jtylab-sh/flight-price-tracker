import { useMutation, useQuery } from "@tanstack/react-query";
import { useEffect, useRef, useState, type RefObject } from "react";
import { useTranslations } from "use-intl";
import type { Schemas } from "../../../../api";
import { Button } from "../../../../ui/Button";
import type { Checkboxes as CheckboxesType } from "../../../../ui/Checkboxes";
import { CopyField } from "../../../../ui/CopyField";
import { Form } from "../../../../ui/Form";
import { FormError } from "../../../../ui/FormError";
import { Icon } from "../../../../ui/Icon";
import { add } from "../../../../ui/icons";
import { Status } from "../../../../ui/Status";
import { TextField } from "../../../../ui/TextField";
import {
  apiKeysQuery,
  createApiKey,
  createProblem,
  type Said,
} from "../../apiKeys";
import { useNameText } from "../../useNameText";

interface Props {
  said: Said;
  setSaid: (said: Said) => void;
  addButton: RefObject<HTMLButtonElement | null>;
  Checkboxes: typeof CheckboxesType;
}

/**
 * Makes a key and shows it this once, until the person is done with it, it
 * is revoked or followed by a new one, or the page is left.
 */
export function NewApiKey({ said, setSaid, addButton, Checkboxes }: Props) {
  const t = useTranslations("apiKeys");
  const problems = useTranslations("passkeys.problems");
  const nameText = useNameText();
  const [name, setName] = useState("");
  // Every key reads; the box is for more.
  const [allowed, setAllowed] = useState<"change"[]>([]);
  const create = useMutation(createApiKey);
  // Not `isPending`: a frozen page can send twice before it is drawn again.
  const sending = useRef(false);
  const { data: keys } = useQuery(apiKeysQuery);
  // Not the mutation's own answer: that goes as soon as the next one starts.
  const [made, setMade] = useState<Schemas["CreatedApiKey"] | null>(null);
  const gone = keys && !keys.some(({ id }) => id === made?.id);
  const secret = gone ? null : made?.key;
  const field = useRef<HTMLInputElement>(null);
  useEffect(() => {
    if (!secret) return;
    field.current?.focus();
    // To copy by hand where the page may not (plain http).
    field.current?.select();
  }, [secret]);
  const problem = create.error && createProblem(create.error);
  return (
    <>
      <Form
        onSubmit={(event) => {
          event.preventDefault();
          // The button waits, but Enter in the field sends the form again.
          if (sending.current) return;
          sending.current = true;
          setSaid(null);
          create.mutate(
            { name: name.trim(), kind: allowed[0] ?? "read" },
            {
              onSuccess: (created) => {
                // The only copy of the secret from here on.
                setMade(created);
                create.reset();
                setName("");
                setAllowed([]);
                setSaid("created");
              },
              onSettled: () => {
                sending.current = false;
              },
            },
          );
        }}
      >
        <TextField
          label={t("name")}
          isRequired
          value={name}
          onChange={setName}
          validate={nameText}
        />
        <Checkboxes
          legend={t("kind")}
          description={t("read")}
          items={[
            { id: "change", label: t("mayChange"), hint: t("mayChangeHint") },
          ]}
          value={allowed}
          onChange={setAllowed}
        />
        {problem && (
          <FormError>
            {problem === "tooMany" ? t(problem) : problems(problem)}
          </FormError>
        )}
        <div>
          <Button
            ref={addButton}
            type="submit"
            variant="tonal"
            isPending={create.isPending}
          >
            <Icon path={add} />
            {t("add")}
          </Button>
        </div>
      </Form>
      <Status>{said && t(said)}</Status>
      {secret && (
        <>
          <CopyField
            label={t("key")}
            value={secret}
            description={t("keyHint")}
            copyLabel={t("copyKey")}
            inputRef={field}
            onCopy={setSaid}
          />
          <Button
            variant="text"
            onPress={() => {
              setMade(null);
              setSaid(null);
              addButton.current?.focus();
            }}
          >
            {t("done")}
          </Button>
        </>
      )}
    </>
  );
}
