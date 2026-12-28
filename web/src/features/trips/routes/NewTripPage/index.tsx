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
import { newTripForm, tripStart } from "../../form";
import { NOTIFY_KINDS } from "../../notify";
import { serverInfoQuery } from "../../queries";
import { toNewTrip } from "../../trips";
import { useCreateTrip } from "../../useCreateTrip";
import { useSubmitProblems } from "../../useSubmitProblems";
import styles from "./index.module.css";

export function NewTripPage() {
  const t = useTranslations("tripForm");
  const server = useQuery(serverInfoQuery);
  const defaults = useQuery(notificationsQuery);
  const create = useCreateTrip();
  useGoOn(create.data && `/trips/${String(create.data.trip.id)}`);
  // Opened from Explore: filled in, and Cancel steps back there.
  const start = tripStart(useLocation().state);
  const reading = useDescribeTrip();
  // The last text with a trip in it: the form starts again with each. Taken
  // from the result, since a callback is lost while sign-in hides the page.
  const [filled, setFilled] = useState<{
    draft: Schemas["TripDraft"];
    count: number;
    /** The refusal there was before: it is of another form. */
    refusal: Error | null;
  } | null>(null);
  const draft = reading.data;
  if (draft && draft !== filled?.draft && saysTrip(draft))
    setFilled({
      draft,
      count: (filled?.count ?? 0) + 1,
      refusal: create.error,
    });
  const problems = useSubmitProblems(
    create.error === filled?.refusal ? null : create.error,
    server.data,
  );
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
        />
      )}
      {/* The form starts from the defaults, or without them when they fail.
          `isFetched` never turns false again, which would wipe what was typed. */}
      {server.data && defaults.isFetched ? (
        <TripForm
          key={filled?.count}
          initial={{
            ...newTripForm(defaults.data),
            ...(filled
              ? fromDraft(filled.draft, server.data.stopChoices)
              : start?.trip),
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
