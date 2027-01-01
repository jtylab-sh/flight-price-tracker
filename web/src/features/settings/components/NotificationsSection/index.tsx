import { useQuery } from "@tanstack/react-query";
import { useEffect, useState } from "react";
import { useTranslations } from "use-intl";
import { useFormat } from "../../../../app/i18n/useFormat";
import { Button } from "../../../../ui/Button";
import { ConfirmDialog } from "../../../../ui/ConfirmDialog";
import { Form } from "../../../../ui/Form";
import { FormError } from "../../../../ui/FormError";
import { Loaded } from "../../../../ui/Loaded";
import { Section } from "../../../../ui/Section";
import { Status } from "../../../../ui/Status";
import { TextField } from "../../../../ui/TextField";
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
const REFUSAL_ID = "notifications-refusal";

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
        <FormError isOld>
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

/** Saving, removing and testing the URLs, with what came of it. */
function UrlsForm({ settings }: { settings: NotificationSettings }) {
  const t = useTranslations("notifications");
  const save = useSaveUrls();
  const test = useSendTest();
  const [text, setText] = useState("");
  const failure = save.error && t(failureOutcome(save.error));
  const isRemoval = save.variables?.length === 0;
  // A refused "Remove all" is said in its dialog.
  const refusal = isRemoval ? null : failure;
  const testText = lastTest(test.error, test.data);
  // "Remove all" goes with the URLs: the focus goes to the heading, unless
  // the person has moved on.
  const removed = save.isSuccess && isRemoval;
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
      <TextField
        label={t("urls")}
        description={
          <>
            {t("urlsHint")}{" "}
            <a href={APPRISE_URLS_DOCS} target="_blank" rel="noreferrer">
              {t("urlsDocs")}
            </a>
          </>
        }
        rows={3}
        spellCheck="false"
        value={text}
        onChange={setText}
        aria-describedby={refusal ? REFUSAL_ID : undefined}
        isRequired
        // Blank lines are no URLs: saved, they would remove the ones there.
        validate={(text) => (parseUrls(text).length > 0 ? null : t("required"))}
      />
      {refusal && <FormError id={REFUSAL_ID}>{refusal}</FormError>}
      <div>
        <Status className={styles.saved} isAlwaysKnown>
          {save.isSuccess && t("saved")}
        </Status>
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
              error={isRemoval ? failure : null}
              onConfirm={() => {
                test.reset();
                save.mutate([]);
              }}
            />
          )}
        </div>
      </div>
      <Status isAlwaysKnown>{testText && t(testText)}</Status>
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
  return (
    <Section
      title={t("title")}
      titleId={TITLE_ID}
      isFocusable
      className={styles.section}
    >
      <Loaded
        read={settings}
        failed={t("loadError")}
        skeleton={styles.skeleton}
      >
        {(data) => (
          <>
            <CurrentUrls settings={data} />
            <UrlsForm settings={data} />
            <TripDefaults settings={data} />
          </>
        )}
      </Loaded>
    </Section>
  );
}
