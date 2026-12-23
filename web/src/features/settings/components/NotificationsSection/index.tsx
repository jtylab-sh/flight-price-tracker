import { useQuery } from "@tanstack/react-query";
import { useEffect, useState } from "react";
import {
  FieldError,
  Label,
  Text,
  TextArea,
  TextField,
} from "react-aria-components";
import { useTranslations } from "use-intl";
import { useFormat } from "../../../../app/i18n/useFormat";
import { Button } from "../../../../ui/Button";
import { ConfirmDialog } from "../../../../ui/ConfirmDialog";
import { Form } from "../../../../ui/Form";
import { FormError } from "../../../../ui/FormError";
import { LoadError } from "../../../../ui/LoadError";
import { Skeleton } from "../../../../ui/Skeleton";
import { useNow } from "../../../../lib/now";
import {
  failureOutcome,
  lastTest,
  parseUrls,
  useSaveUrls,
  useSendTest,
  type NotificationSettings,
} from "../../notifications";
import { notificationsQuery } from "../../queries";
import { TripDefaults } from "../TripDefaults";
import styles from "./index.module.css";

const APPRISE_URLS_DOCS =
  "https://github.com/caronc/apprise/wiki#notification-services";

const TITLE_ID = "notifications-title";

/** Whether the server sends alerts, the last failure, the saved URLs masked. */
function CurrentUrls({ settings }: { settings: NotificationSettings }) {
  const t = useTranslations("notifications");
  const format = useFormat();
  const now = useNow();
  const failure = settings.lastFailure;
  return (
    <>
      {!settings.alertsAvailable && <p className={styles.off}>{t("off")}</p>}
      {failure && (
        <FormError>
          {t("lastFailure", {
            time: format.relativeTime(new Date(failure.at), now),
            error: failure.error,
          })}
        </FormError>
      )}
      {settings.urlsSet ? (
        <div>
          <p>{t("current")}</p>
          <ul className={styles.masked}>
            {settings.maskedUrls.map((url, index) => (
              <li key={index}>
                <code>{url}</code>
              </li>
            ))}
          </ul>
        </div>
      ) : (
        <p>{t("none")}</p>
      )}
    </>
  );
}

/** The outlined text field of ui/TextField, as a text area. */
function UrlsField(props: { value: string; onChange: (text: string) => void }) {
  const t = useTranslations("notifications");
  return (
    <TextField
      className={styles.field}
      {...props}
      isRequired
      // Blank lines are no URLs: saved, they would remove the ones there.
      validate={(text) => (parseUrls(text).length > 0 ? null : t("required"))}
    >
      <Label className={styles.label}>{t("urls")}</Label>
      <TextArea className={styles.input} rows={3} spellCheck="false" />
      <Text slot="description" className={styles.description}>
        {t("urlsHint")}{" "}
        <a href={APPRISE_URLS_DOCS} target="_blank" rel="noreferrer">
          {t("urlsDocs")}
        </a>
      </Text>
      <FieldError className={styles.error}>{t("required")}</FieldError>
    </TextField>
  );
}

/** Saving, removing and testing the URLs, with what came of it. */
function UrlsForm({ settings }: { settings: NotificationSettings }) {
  const t = useTranslations("notifications");
  const save = useSaveUrls();
  const test = useSendTest();
  const [text, setText] = useState("");
  const saveFailure = save.error && t(failureOutcome(save.error));
  const testText = lastTest(test.error, test.data);
  // "Remove all" goes with the URLs: the focus goes to the heading, unless
  // the person has moved on.
  const removed = save.isSuccess && save.variables.length === 0;
  useEffect(() => {
    if (removed && document.activeElement === document.body)
      document.getElementById(TITLE_ID)?.focus();
  }, [removed]);
  return (
    <Form
      onSubmit={(event) => {
        event.preventDefault();
        test.reset();
        save.mutate(parseUrls(text), {
          onSuccess: () => {
            // What was typed while it was saved is still to be saved.
            setText((now) => (now === text ? "" : now));
          },
        });
      }}
    >
      <UrlsField value={text} onChange={setText} />
      {saveFailure && <FormError>{saveFailure}</FormError>}
      {save.isSuccess && <p role="status">{t("saved")}</p>}
      <div className={styles.actions}>
        <Button type="submit" isPending={save.isPending}>
          {settings.urlsSet ? t("replace") : t("save")}
        </Button>
        {settings.urlsSet && settings.alertsAvailable && (
          <Button
            variant="tonal"
            isPending={test.isPending}
            onPress={() => {
              save.reset();
              test.mutate();
            }}
          >
            {t("test")}
          </Button>
        )}
        {settings.urlsSet && (
          <ConfirmDialog
            label={t("remove")}
            title={t("removeTitle")}
            body={t("removeBody")}
            confirmLabel={t("remove")}
            cancelLabel={t("cancel")}
            isPending={save.isPending}
            error={saveFailure}
            onConfirm={() => {
              test.reset();
              save.mutate([]);
            }}
          />
        )}
      </div>
      {testText && <p role="status">{t(testText)}</p>}
    </Form>
  );
}

/**
 * Where alerts go. The saved URLs are secrets the server only shows masked,
 * so the field starts empty and saving replaces them all.
 */
export function NotificationsSection() {
  const t = useTranslations("notifications");
  const settings = useQuery(notificationsQuery);
  let body;
  if (settings.data) {
    body = (
      <>
        <CurrentUrls settings={settings.data} />
        <UrlsForm settings={settings.data} />
        <TripDefaults settings={settings.data} />
      </>
    );
  } else if (settings.isError) {
    body = (
      <LoadError
        message={t("loadError")}
        retryLabel={t("retry")}
        onRetry={() => {
          void settings.refetch();
        }}
      />
    );
  } else body = <Skeleton className={styles.skeleton} />;
  return (
    <section className={styles.section} aria-labelledby={TITLE_ID}>
      <h2 id={TITLE_ID} tabIndex={-1}>
        {t("title")}
      </h2>
      {body}
    </section>
  );
}
