import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useEffect, useRef, useState, type RefObject } from "react";
import { useTranslations } from "use-intl";
import { useSessionEnded } from "../../../../app/session/authStatus";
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
  isCreating,
  keptKey,
  type NewKey,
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
 * is revoked or followed by a new one, the session ends or the page is left.
 */
export function NewApiKey({ said, setSaid, addButton, Checkboxes }: Props) {
  const t = useTranslations("apiKeys");
  const problems = useTranslations("passkeys.problems");
  const nameText = useNameText();
  const [name, setName] = useState("");
  // Every key reads; the box is for more.
  const [allowed, setAllowed] = useState<"change"[]>([]);
  const client = useQueryClient();
  const { data: keys } = useQuery(apiKeysQuery);
  // Not the mutation's own answer: that goes as soon as the next one starts.
  const [made, setMade] = useState<NewKey | null>(null);
  const kept = keptKey(made, useSessionEnded());
  if (kept !== made) setMade(kept);
  const create = useMutation(
    createApiKey((created) => {
      // The only copy of the secret from here on.
      setMade({ id: created.id, key: created.key });
      create.reset();
      setName("");
      setAllowed([]);
      setSaid("created");
    }),
  );
  const gone = keys && !keys.some(({ id }) => id === kept?.id);
  const secret = gone ? null : kept?.key;
  const words = kept && !kept.key && !gone ? "forgotten" : said;
  const field = useRef<HTMLInputElement>(null);
  useEffect(() => {
    if (!secret) return;
    field.current?.focus();
    // To copy by hand where the page may not (plain http).
    field.current?.select();
  }, [secret]);
  // The key it speaks of was revoked, or there is room for one again.
  const isOver =
    create.isError &&
    said === "revoked" &&
    !keys?.some((key) => key.name === create.variables.name);
  const { reset } = create;
  useEffect(() => {
    if (isOver) reset();
  }, [isOver, reset]);
  const problem = create.error && createProblem(create.error);
  return (
    <>
      <Form
        onSubmit={(event) => {
          event.preventDefault();
          // `Form` refuses a second send once the button is drawn waiting. A
          // frozen page can send twice before that.
          if (isCreating(client)) return;
          setSaid(null);
          create.mutate({ name: name.trim(), kind: allowed[0] ?? "read" });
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
            {problem === "failed" ? problems(problem) : t(problem)}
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
      <Status>{words && t(words)}</Status>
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
