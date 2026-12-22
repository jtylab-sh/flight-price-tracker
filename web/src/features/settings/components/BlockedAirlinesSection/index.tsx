import { useQuery } from "@tanstack/react-query";
import { useRef } from "react";
import { useTranslations } from "use-intl";
import { Chips } from "../../../../ui/Chips";
import { FormError } from "../../../../ui/FormError";
import { LoadError } from "../../../../ui/LoadError";
import { Skeleton } from "../../../../ui/Skeleton";
import {
  blockedAirlinesQuery,
  saveFailure,
  shownLists,
  useSaveBlockedAirlines,
  type Airline,
  type SafetyList,
} from "../../airlines";
import { AirlineSearch } from "../AirlineSearch";
import { SafetyLists } from "../SafetyLists";
import styles from "./index.module.css";

/**
 * The blocked airlines as chips, a box to add one, and the safety lists. A
 * code the server no longer knows shows as itself, and can be removed.
 */
function BlockedAirlines({
  blocked,
  lists,
}: {
  blocked: readonly Airline[];
  lists: readonly SafetyList[];
}) {
  const t = useTranslations("airlines");
  const save = useSaveBlockedAirlines();
  const search = useRef<HTMLInputElement>(null);
  const codes = blocked.map(({ code }) => code);
  return (
    <>
      {blocked.length > 0 ? (
        <Chips
          label={t("list")}
          items={blocked.map(({ code, name }) => ({
            id: code,
            label: name ?? code,
            removeLabel: t("remove", { airline: name ?? code }),
          }))}
          isDisabled={save.isPending}
          onRemove={(removed) => {
            const rest = codes.filter((code) => code !== removed);
            // The chips move the focus to the next one; after the last, here.
            if (rest.length === 0) search.current?.focus();
            save.mutate({ airlines: rest });
          }}
        />
      ) : (
        <p className={styles.none}>{t("none")}</p>
      )}
      <AirlineSearch
        blocked={codes}
        inputRef={search}
        isPending={save.isPending}
        onAdd={(code) => {
          save.mutate({ airlines: [...codes, code] });
        }}
      />
      {/* Held like the chips and the search while a save runs: a second
          save would leave only its own outcome, so a failed first one
          would go unseen. */}
      <SafetyLists
        lists={shownLists(lists, save.isPending ? save.variables : undefined)}
        isPending={save.isPending}
        onChange={(safetyLists) => {
          save.mutate({ safetyLists });
        }}
      />
      {save.error && <FormError>{t(saveFailure(save.error))}</FormError>}
    </>
  );
}

/** Airlines whose prices the account never wants to see. */
export function BlockedAirlinesSection() {
  const t = useTranslations("airlines");
  const blocked = useQuery(blockedAirlinesQuery);
  let body;
  if (blocked.data) {
    body = (
      <BlockedAirlines
        blocked={blocked.data.airlines}
        lists={blocked.data.safetyLists}
      />
    );
  } else if (blocked.isError) {
    body = (
      <LoadError
        message={t("loadError")}
        retryLabel={t("retry")}
        onRetry={() => {
          void blocked.refetch();
        }}
      />
    );
  } else body = <Skeleton className={styles.skeleton} />;
  return (
    <section className={styles.section} aria-labelledby="airlines-title">
      <h2 id="airlines-title">{t("title")}</h2>
      <p>{t("intro")}</p>
      {body}
    </section>
  );
}
