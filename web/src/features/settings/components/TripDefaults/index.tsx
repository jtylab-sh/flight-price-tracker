import { useQuery } from "@tanstack/react-query";
import { useTranslations } from "use-intl";
import { useFormat } from "../../../../app/i18n/useFormat";
import { Button } from "../../../../ui/Button";
import { Checkboxes } from "../../../../ui/Checkboxes";
import { FormError } from "../../../../ui/FormError";
import { Status } from "../../../../ui/Status";
import { notifyList } from "../../../trips/notify";
import { serverInfoQuery } from "../../../trips/queries";
import {
  failureOutcome,
  lastTest,
  useSaveTripDefaults,
  useSendDigest,
  type NotificationSettings,
} from "../../notifications";
import styles from "./index.module.css";

/**
 * When the weekly summary goes out, in the reader's own time zone: the
 * weekday and time of the next one (`GET /api/server`), every week.
 */
function useDigestTime(): string | null {
  const t = useTranslations("notifications");
  const format = useFormat();
  const next = useQuery(serverInfoQuery).data?.nextDigestAt;
  if (!next) return null;
  const at = new Date(next);
  return t("digestWhen", {
    // `getDay` counts from Sunday, `weekday` from Monday.
    weekday: format.weekday((at.getDay() + 6) % 7, "long"),
    time: format.time(at),
    one: at.getHours() === 1 ? "yes" : "no",
  });
}

/**
 * What a new trip sends at first (each trip then keeps its own), when the
 * weekly summary goes out, and "Send it now". Not shown without Apprise,
 * which the section already says; without URLs it says why nothing is sent.
 */
export function TripDefaults({ settings }: { settings: NotificationSettings }) {
  const t = useTranslations("notifications");
  const when = useDigestTime();
  const save = useSaveTripDefaults();
  const send = useSendDigest();
  if (!settings.alertsAvailable) return null;
  const saving = save.isPending ? save.variables : undefined;
  const shown = { ...settings, ...saving };
  const sent = lastTest(send.error, send.data, "digestDelivered");
  return (
    <div className={styles.defaults}>
      <Checkboxes
        legend={t("defaults")}
        description={t("defaultsHint")}
        items={[
          { id: "newLowAlerts", label: t("newLow") },
          { id: "weeklyDigest", label: t("digest"), hint: when },
        ]}
        value={notifyList(shown)}
        onChange={(on, kind) => {
          send.reset();
          // Only what was pressed: the other one may have changed elsewhere.
          save.mutate({ ...saving, [kind]: on.includes(kind) });
        }}
      />
      {save.error && <FormError>{t(failureOutcome(save.error))}</FormError>}
      <Status isAlwaysKnown>{save.isSuccess && t("saved")}</Status>
      {settings.urlsSet ? (
        <Button
          variant="tonal"
          isPending={send.isPending}
          onPress={() => {
            save.reset();
            send.mutate();
          }}
        >
          {t("digestNow")}
        </Button>
      ) : (
        <p className={styles.hint}>{t("digestNoUrls")}</p>
      )}
      <Status isAlwaysKnown>{sent && t(sent)}</Status>
    </div>
  );
}
