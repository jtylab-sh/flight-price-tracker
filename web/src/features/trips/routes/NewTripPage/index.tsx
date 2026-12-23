import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { useLocation } from "react-router";
import { useTranslations } from "use-intl";
import type { Schemas } from "../../../../api";
import { PageSkeleton } from "../../../../app/shell/PageSkeleton";
import { useGoOn } from "../../../../app/shell/Shell";
import { LoadError } from "../../../../ui/LoadError";
import { PageTitle } from "../../../../ui/PageTitle";
import { DescribeTrip } from "../../components/DescribeTrip";
import { TripForm } from "../../components/TripForm";
import { notificationsQuery } from "../../../settings/queries";
import { fromDraft, saysTrip, useDescribeTrip } from "../../describe";
import { newTripForm, tripStart, type TripFormValues } from "../../form";
import { useCreateTrip } from "../../mutations";
import { NOTIFY_KINDS } from "../../notify";
import { serverInfoQuery } from "../../queries";
import { toNewTrip } from "../../trips";
import { useSubmitProblems } from "../../useSubmitProblems";
import styles from "./index.module.css";

export function NewTripPage() {
  const t = useTranslations("tripForm");
  const server = useQuery(serverInfoQuery);
  const defaults = useQuery(notificationsQuery);
  const create = useCreateTrip();
  useGoOn(create.data && `/trips/${String(create.data.trip.id)}`);
  const problems = useSubmitProblems(create.error, server.data);
  // Opened from Explore: filled in, and Cancel steps back there.
  const start = tripStart(useLocation().state);
  const reading = useDescribeTrip();
  // The last text read; the form starts again with each.
  const [filled, setFilled] = useState<{
    trip: Partial<TripFormValues>;
    at: number;
  } | null>(null);
  // Also until the trip opens: Enter held down would add it again.
  const isSaving = create.isPending || create.isSuccess;
  return (
    <section className={styles.page} aria-labelledby="new-trip-title">
      <PageTitle id="new-trip-title">{t("addTitle")}</PageTitle>
      {server.data?.maxDescriptionLength && defaults.isFetched && (
        <DescribeTrip
          reading={reading}
          maxLength={server.data.maxDescriptionLength}
          isDisabled={isSaving}
          onRead={(draft) => {
            if (!saysTrip(draft)) return;
            // A refusal was of the form before.
            create.reset();
            const trip = fromDraft(draft, server.data.stopChoices);
            setFilled({ trip, at: Date.now() });
          }}
        />
      )}
      {/* The form starts from the defaults, or without them when they fail.
          `isFetched` never turns false again, which would wipe what was typed. */}
      {server.data && defaults.isFetched ? (
        <TripForm
          key={filled?.at}
          initial={{
            ...newTripForm(defaults.data),
            ...(filled ?? start)?.trip,
          }}
          isFilled={filled !== null}
          alertsAvailable={defaults.data?.alertsAvailable ?? false}
          server={server.data}
          serverErrors={problems.fieldErrors}
          formError={problems.formError}
          isPending={isSaving}
          submitLabel={t("save")}
          cancelTo={start?.cancelTo ?? "/trips"}
          cancelBack={start !== null}
          onSubmit={(values, start) => {
            // A text still being read would start the form again.
            reading.reset();
            const trip: Schemas["NewTrip"] = toNewTrip(values);
            // Not changed: the server's default, maybe newer than this one.
            for (const kind of NOTIFY_KINDS)
              if (values.notify?.[kind] === start.notify?.[kind])
                trip[kind] = undefined;
            create.mutate(trip);
          }}
        />
      ) : server.isError ? (
        <LoadError
          message={t("loadFailed")}
          retryLabel={t("retry")}
          onRetry={() => void server.refetch()}
        />
      ) : (
        <PageSkeleton />
      )}
    </section>
  );
}
