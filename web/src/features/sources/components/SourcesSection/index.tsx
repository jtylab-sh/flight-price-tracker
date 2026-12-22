import { useQuery } from "@tanstack/react-query";
import { useTranslations } from "use-intl";
import { useNow } from "../../../../lib/now";
import { LoadError } from "../../../../ui/LoadError";
import { Skeleton } from "../../../../ui/Skeleton";
import { serverInfoQuery } from "../../../trips/queries";
import { sourceStatus, type SourceInfo } from "../../sources";
import { useSourceText } from "../../useSourceText";
import styles from "./index.module.css";

const DOCS =
  "https://github.com/jtylab-sh/flight-price-tracker/blob/main/docs/configuration.md#price-sources";

/** One source: on, held or off and why, its caps, and for the admin its use. */
function SourceItem({ info, now }: { info: SourceInfo; now: number }) {
  const text = useSourceText();
  const details = [
    text.status(sourceStatus(info, now), info.setting, now),
    text.limit(info),
    text.usage(info),
  ];
  return (
    <li className={styles.item}>
      <span className={styles.name}>{text.name(info.source)}</span>
      {details.map(
        (detail, index) =>
          detail && (
            <span key={index} className={styles.detail}>
              {detail}
            </span>
          ),
      )}
    </li>
  );
}

/**
 * The server's price sources, read only: the admin sets them with
 * environment variables.
 */
export function SourcesSection() {
  const t = useTranslations("sources");
  const server = useQuery(serverInfoQuery);
  const now = useNow();
  let body;
  if (server.data) {
    body = (
      <ul className={styles.list}>
        {server.data.sources.map((info) => (
          <SourceItem key={info.source} info={info} now={now} />
        ))}
      </ul>
    );
  } else if (server.isError) {
    body = (
      <LoadError
        message={t("loadError")}
        retryLabel={t("retry")}
        onRetry={() => {
          void server.refetch();
        }}
      />
    );
  } else body = <Skeleton className={styles.skeleton} />;
  return (
    <section className={styles.section} aria-labelledby="sources-title">
      <h2 id="sources-title">{t("title")}</h2>
      <p>
        {t("settingsIntro")}{" "}
        <a href={DOCS} target="_blank" rel="noreferrer">
          {t("settingsDocs")}
        </a>
      </p>
      {body}
    </section>
  );
}
