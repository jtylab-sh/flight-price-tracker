import type { UseMutationResult } from "@tanstack/react-query";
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
import { createProblem } from "../../apiKeys";
import { useNameText } from "../../useNameText";

type NewKey = Schemas["NewApiKey"];

interface Props {
  /** The making of a key. Its answer is the only copy of the secret: `reset` forgets it. */
  create: UseMutationResult<Schemas["CreatedApiKey"], Error, NewKey>;
  addButton: RefObject<HTMLButtonElement | null>;
  Checkboxes: typeof CheckboxesType;
}

/**
 * Makes a key and shows it this once, until the person is done with it,
 * makes another, revokes it or leaves the page.
 */
export function NewApiKey({ create, addButton, Checkboxes }: Props) {
  const t = useTranslations("apiKeys");
  const problems = useTranslations("passkeys.problems");
  const nameText = useNameText();
  const [name, setName] = useState("");
  // Every key reads; the box is for more.
  const [allowed, setAllowed] = useState<"change"[]>([]);
  const [said, setSaid] = useState<"created" | "copied" | "failed" | null>(
    null,
  );
  const secret = create.data?.key;
  const field = useRef<HTMLInputElement>(null);
  useEffect(() => {
    if (secret) field.current?.focus();
  }, [secret]);
  const problem = create.error && createProblem(create.error);
  return (
    <>
      <Form
        onSubmit={(event) => {
          event.preventDefault();
          setSaid(null);
          create.mutate(
            { name: name.trim(), kind: allowed[0] ?? "read" },
            {
              onSuccess: () => {
                setName("");
                setAllowed([]);
                setSaid("created");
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
              create.reset();
              addButton.current?.focus();
            }}
          >
            {t("done")}
          </Button>
        </>
      )}
      <Status>{secret && said && t(said)}</Status>
    </>
  );
}
