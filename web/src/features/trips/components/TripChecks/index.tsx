import { useTranslations } from "use-intl";
import { useFormat } from "../../../../app/i18n/useFormat";
import { useGoOn } from "../../../../app/shell/Shell";
import { Button } from "../../../../ui/Button";
import { ButtonLink } from "../../../../ui/ButtonLink";
import { ConfirmDialog } from "../../../../ui/ConfirmDialog";
import { FormError } from "../../../../ui/FormError";
import { Icon } from "../../../../ui/Icon";
import { edit, pause, playArrow, refresh } from "../../../../ui/icons";
import { Status } from "../../../../ui/Status";
import { useCheckNow, useDeleteTrip } from "../../actions";
import { useUpdateTrip } from "../../mutations";
import type { Trip } from "../../trips";
import { useActionProblem } from "../../useActionProblem";
import styles from "./index.module.css";

interface Props {
  trip: Trip;
  priceSource: boolean;
  /** Minutes after a check before Check now is allowed; undefined while loading. */
  checkNowGap: number | undefined;
  /** From `useNow`, for when it was and will be checked. */
  now: number;
}

/** When the trip was and will be checked, and what can be done with it. */
export function TripChecks({ trip, priceSource, checkNowGap, now }: Props) {
  const t = useTranslations("trip");
  const check = useCheckNow(trip.id);
  const update = useUpdateTrip(trip.id);
  const remove = useDeleteTrip(trip.id);
  useGoOn(remove.isSuccess && "/trips");
  const problemText = useActionProblem(checkNowGap, now);
  // Only the latest action speaks: a success clears an older refusal.
  const latest = check.submittedAt >= update.submittedAt ? "check" : "update";
  const problem = problemText(latest, latest === "check" ? check : update);
  // Not checked since the answer to Check now.
  const waiting = check.data?.trip.lastCheckedAt === trip.lastCheckedAt;
  const over = trip.status === "over";
  return (
    <section className={styles.checks} aria-labelledby="checks-title">
      <h2 id="checks-title" className={styles.title}>
        {t("checksTitle")}
      </h2>
      <Schedule trip={trip} priceSource={priceSource} now={now}>
        {latest === "check" && waiting ? t("checkQueued") : ""}
      </Schedule>
      <div className={styles.actions}>
        {!over && (
          <Button
            isDisabled={
              trip.paused || !priceSource || trip.status === "no_source"
            }
            isPending={check.isPending}
            onPress={() => {
              check.mutate();
            }}
          >
            <Icon path={refresh} />
            {t("checkNow")}
          </Button>
        )}
        {!over && (
          <Button
            variant="tonal"
            isPending={update.isPending}
            onPress={() => {
              update.mutate({ paused: !trip.paused });
            }}
          >
            <Icon path={trip.paused ? playArrow : pause} />
            {trip.paused ? t("resume") : t("pause")}
          </Button>
        )}
        <ButtonLink variant="tonal" to={`/trips/${String(trip.id)}/edit`}>
          <Icon path={edit} />
          {t("edit")}
        </ButtonLink>
        <DeleteTrip
          isPending={remove.isPending}
          error={problemText("delete", remove)}
          onConfirm={() => {
            remove.mutate();
          }}
        />
      </div>
      {problem && <FormError>{problem}</FormError>}
    </section>
  );
}

interface DeleteProps {
  isPending: boolean;
  error: string | null;
  onConfirm: () => void;
}

/** Delete, after a confirmation that names what goes with the trip. */
function DeleteTrip(props: DeleteProps) {
  const t = useTranslations("trip");
  return (
    <ConfirmDialog
      label={t("delete")}
      title={t("deleteTitle")}
      body={t("deleteBody")}
      confirmLabel={t("deleteConfirm")}
      cancelLabel={t("cancel")}
      {...props}
    />
  );
}

/** The checks so far and next; `children` is news about a requested check. */
function Schedule({
  trip,
  priceSource,
  children,
  now,
}: Omit<Props, "checkNowGap"> & { children: string }) {
  const t = useTranslations("trip");
  const format = useFormat();
  const time = (at: string) => format.relativeTime(new Date(at), now);
  const next = () => {
    if (trip.status === "over") return t("overNote");
    if (trip.paused) return t("pausedNote");
    if (!priceSource) return t("noSourceNote");
    // A source the server has cannot price this kind of trip.
    if (trip.status === "no_source") return t("noTypeSourceNote");
    if (trip.nextCheckAt === null) return t("noSourceNote");
    const key = trip.lastCheckedAt ? "nextCheck" : "firstCheck";
    return t(key, { time: time(trip.nextCheckAt) });
  };
  return (
    <div className={styles.schedule}>
      <span>
        {trip.lastCheckedAt
          ? t("lastCheck", { time: time(trip.lastCheckedAt) })
          : t("neverChecked")}
      </span>
      <span>{next()}</span>
      <Status>{children}</Status>
    </div>
  );
}
