import { keepPreviousData, useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { flushSync } from "react-dom";
import { useTranslations } from "use-intl";
import { PageSkeleton } from "../../../../app/shell/PageSkeleton";
import { useNow } from "../../../../lib/now";
import { GlobeLayout } from "../../../../ui/GlobeLayout";
import { LoadError } from "../../../../ui/LoadError";
import { PageTitle } from "../../../../ui/PageTitle";
import { useAirports } from "../../../airports/useAirports";
import { serverInfoQuery } from "../../../trips/queries";
import { DestinationList, rowId } from "../../components/DestinationList";
import { ExploreForm } from "../../components/ExploreForm";
import { ExploreGlobe } from "../../components/ExploreGlobe";
import { ExploreResults } from "../../components/ExploreResults";
import { exploreQuery } from "../../queries";
import type { ExploreSearch } from "../../search";
import { useExploreSearch } from "../../useExploreSearch";

/** "Where can I go cheaply?": the cheapest destinations for a month, ranked and on the globe. */
export function ExplorePage() {
  const t = useTranslations("explore");
  const server = useQuery(serverInfoQuery);
  const explore = useExploreSearch(server.data);
  const airports = useAirports();
  const now = useNow();
  const [highlighted, setHighlighted] = useState<string | null>(null);
  const [chosen, setChosen] = useState<string | null>(null);
  const configured =
    server.data?.sources.find(({ source }) => source === "travelpayouts")
      ?.configured ?? false;
  // The search that runs; the form may show changes still settling.
  const search = explore?.searched;
  const runs = configured && search !== undefined && search.origins.length > 0;
  // A new search keeps the last results on screen until its own arrive.
  const results = useQuery({
    ...exploreQuery(search ?? NO_SEARCH, server.data?.defaultCurrency ?? ""),
    enabled: runs,
    placeholderData: keepPreviousData,
  });
  // A browser clock behind the server's would see fares in the future.
  const options = (runs ? results.data : [])?.map((option) => ({
    ...option,
    observedAt: new Date(
      Math.min(Date.parse(option.observedAt), now),
    ).toISOString(),
  }));
  return (
    <GlobeLayout
      labelledBy="explore-title"
      header={
        <>
          <PageTitle id="explore-title">{t("title")}</PageTitle>
          {/* In the header: on a phone the search comes before the globe. */}
          {server.data && explore && (
            <ExploreForm
              search={explore.search}
              change={explore.change}
              adjust={explore.adjust}
              bad={explore.bad}
              server={server.data}
              today={explore.today}
            />
          )}
        </>
      }
      globe={
        <ExploreGlobe
          options={options ?? (results.isError ? [] : undefined)}
          highlighted={highlighted ?? chosen}
          onHighlight={setHighlighted}
          onChoose={(code) => {
            // Shown at once, so the row can be scrolled to.
            flushSync(() => {
              setChosen(code);
            });
            document
              .getElementById(rowId(code))
              ?.scrollIntoView({ block: "nearest" });
          }}
        />
      }
    >
      {server.isError && (
        <LoadError
          message={t("loadFailed")}
          retryLabel={t("retry")}
          onRetry={() => void server.refetch()}
          stale={server.data !== undefined}
        />
      )}
      {server.isPending && <PageSkeleton />}
      {server.data && explore && (
        <ExploreResults
          server={server.data}
          search={explore.searched}
          results={results}
        >
          {options && options.length > 0 && (
            <DestinationList
              options={options}
              search={explore.search}
              flush={explore.flush}
              byCode={airports.data?.byCode}
              highlighted={highlighted ?? chosen}
              chosen={chosen}
              onHighlight={setHighlighted}
              onChoose={setChosen}
              busy={results.isPlaceholderData}
              today={explore.today}
              now={now}
            />
          )}
        </ExploreResults>
      )}
    </GlobeLayout>
  );
}

// Holds the query's place while there is no search to run.
const NO_SEARCH: ExploreSearch = {
  origins: [],
  month: "",
  minDays: 0,
  maxDays: 0,
  maxPrice: null,
  direct: false,
};
