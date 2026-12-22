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
  useSaveBlockedAirlines,
  type Airline,
} from "../../airlines";
import { AirlineSearch } from "../AirlineSearch";
import styles from "./index.module.css";

/**
 * The blocked airlines as chips, and a box to add one. A code the server no
 * longer knows shows as itself, and can be removed.
 */
function BlockedAirlines({ blocked }: { blocked: readonly Airline[] }) {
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
            save.mutate(rest);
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
          save.mutate([...codes, code]);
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
    body = <BlockedAirlines blocked={blocked.data.airlines} />;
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
