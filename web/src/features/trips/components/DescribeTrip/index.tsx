import { useEffect, useRef, useState } from "react";
import { useTranslations } from "use-intl";
import { ApiError } from "../../../../api";
import { useFormat } from "../../../../app/i18n/useFormat";
import { focusMain } from "../../../../app/shell/Shell";
import { useNow } from "../../../../lib/now";
import { Button } from "../../../../ui/Button";
import { Form } from "../../../../ui/Form";
import { FormError } from "../../../../ui/FormError";
import { Status } from "../../../../ui/Status";
import { TextField } from "../../../../ui/TextField";
import { saysTrip, type useDescribeTrip } from "../../describe";
import styles from "./index.module.css";

type Reading = ReturnType<typeof useDescribeTrip>;

interface Props {
  reading: Reading;
  /** The longest text the server reads. */
  maxLength: number;
  isDisabled: boolean;
}

/** A trip in the person's own words, read by a model to fill in the form. */
export function DescribeTrip({ reading, maxLength, isDisabled }: Props) {
  const t = useTranslations("describeTrip");
  const problems = useTranslations("tripForm.problems");
  const result = useResult(reading);
  const failure = useFailure(reading);
  const [text, setText] = useState("");
  const [isMissing, setIsMissing] = useState(false);
  // What the page showed at the last press. A second press can come before the
  // page shows the first; each reading that ends or is dropped shows anew.
  const pressed = useRef<Reading>(null);
  const length = Array.from(text.trim()).length;
  const problem =
    length > maxLength
      ? problems("too_long", { max: maxLength })
      : isMissing && length === 0
        ? problems("required")
        : null;

  // The form starts again: the focus goes with the field that had it.
  useEffect(() => {
    if (reading.isSuccess && document.activeElement === document.body)
      focusMain();
  }, [reading.isSuccess]);

  return (
    <Form
      aria-labelledby="describe-title"
      validationBehavior="aria"
      onSubmit={(event) => {
        event.preventDefault();
        setIsMissing(length === 0);
        if (length === 0 || problem) {
          reading.reset();
          event.currentTarget.querySelector("textarea")?.focus();
        } else if (pressed.current !== reading) {
          pressed.current = reading;
          reading.mutate(text);
        }
      }}
    >
      <h2 id="describe-title" className={styles.title}>
        {t("title")}
      </h2>
      <TextField
        label={t("label")}
        description={t("hint")}
        rows={4}
        value={text}
        onChange={setText}
        validate={() => problem}
      />
      <div className={styles.action}>
        <Button
          type="submit"
          variant="tonal"
          isPending={reading.isPending}
          isDisabled={isDisabled}
        >
          {t("fill")}
        </Button>
      </div>
      <Status>{reading.isPending ? t("reading") : !problem && result}</Status>
      {!problem && failure && <FormError>{failure}</FormError>}
    </Form>
  );
}

/** What was read, in words; nothing before there is an answer. */
function useResult({ data }: Reading): string | null {
  const t = useTranslations("describeTrip");
  const format = useFormat();
  if (!data) return null;
  if (!saysTrip(data)) return t("nothing");
  const { notFound } = data;
  if (notFound.length === 0) return t("done");
  return `${t("done")} ${t("places", { places: format.list(notFound) })}`;
}

/** Why the text was not read; nothing once a limit is over. */
function useFailure({ error, submittedAt }: Reading): string | null {
  const t = useTranslations("describeTrip");
  const format = useFormat();
  const now = useNow();
  if (!error) return null;
  if (!(error instanceof ApiError) || error.problem?.code !== "readings_used")
    return t("failed");
  const retryAt = submittedAt + (error.retryAfter ?? 0) * 1000;
  if (retryAt <= now) return null;
  return t("limit", { time: format.relativeTime(new Date(retryAt), now) });
}
