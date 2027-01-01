import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useEffect, useRef, useState, type RefObject } from "react";
import { useTranslations } from "use-intl";
import { isOverlayFocused } from "../../../../lib/focus";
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
  CREATING,
  type Making,
  type Said,
} from "../../apiKeys";
import { useNameText } from "../../useNameText";

interface Props {
  making: Making;
  setMaking: (change: Partial<Making>) => void;
  said: Said;
  setSaid: (said: Said) => void;
  addButton: RefObject<HTMLButtonElement | null>;
  Checkboxes: typeof CheckboxesType;
}

/**
 * Makes a key and shows it this once, until the person is done with it, it
 * is revoked or followed by a new one, or the page is left. Only this
 * component has the secret: the section throws it away when the session ends.
 */
export function NewApiKey({
  making,
  setMaking,
  said,
  setSaid,
  addButton,
  Checkboxes,
}: Props) {
  const t = useTranslations("apiKeys");
  const problems = useTranslations("passkeys.problems");
  const nameText = useNameText();
  const { name, allowed, isSent, made, problem } = making;
  const client = useQueryClient();
  const { data: keys } = useQuery(apiKeysQuery);
  // Not the mutation's own answer: that goes as soon as the next one starts.
  const [secret, setSecret] = useState<string | null>(null);
  const create = useMutation({
    ...createApiKey((created) => {
      // The only copy of the secret from here on.
      setSecret(created.key);
      create.reset();
      setMaking({ name: "", allowed: [], isSent: false, made: created.id });
      setSaid("created");
    }),
    onError: (error, asked, after = 0) => {
      const why = createProblem(error);
      setMaking({ isSent: false, problem: { why, name: asked.name, after } });
    },
  });
  const isThere =
    made !== null && (!keys || keys.some(({ id }) => id === made));
  const shown = isThere ? secret : null;
  const field = useRef<HTMLInputElement>(null);
  useEffect(() => {
    if (!shown || isOverlayFocused()) return;
    field.current?.focus();
    // To copy by hand where the page may not (plain http).
    field.current?.select();
  }, [shown]);
  return (
    <>
      <Form
        onSubmit={(event) => {
          event.preventDefault();
          // `Form` refuses a second send once the button is drawn waiting. A
          // frozen page can send twice before that.
          if (client.isMutating(CREATING)) return;
          setSaid(null);
          setMaking({ isSent: true, problem: null });
          create.mutate({ name: name.trim(), kind: allowed[0] ?? "read" });
        }}
      >
        <TextField
          label={t("name")}
          isRequired
          value={name}
          onChange={(text) => {
            setMaking({ name: text });
          }}
          validate={nameText}
        />
        <Checkboxes
          legend={t("kind")}
          description={t("read")}
          items={[
            { id: "change", label: t("mayChange"), hint: t("mayChangeHint") },
          ]}
          value={allowed}
          onChange={(chosen) => {
            setMaking({ allowed: chosen });
          }}
        />
        {problem && (
          <FormError>
            {problem.why === "failed" ? problems("failed") : t(problem.why)}
          </FormError>
        )}
        <div>
          <Button
            ref={addButton}
            type="submit"
            variant="tonal"
            isPending={isSent}
          >
            <Icon path={add} />
            {t("add")}
          </Button>
        </div>
      </Form>
      {isThere && !secret && <p>{t("forgotten")}</p>}
      <Status>{said && t(said)}</Status>
      {shown && (
        <>
          <CopyField
            label={t("key")}
            value={shown}
            description={t("keyHint")}
            copyLabel={t("copyKey")}
            inputRef={field}
            onCopy={setSaid}
          />
          <Button
            variant="text"
            onPress={() => {
              setSecret(null);
              setMaking({ made: null });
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
