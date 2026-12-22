import { useTranslations } from "use-intl";
import { useFormat } from "../../../../app/i18n/useFormat";
import { Globe } from "../../../../ui/Globe";
import { useAirports } from "../../../airports/useAirports";
import type { PriceOption } from "../../../trips/trips";
import { destinationMarkers } from "../../markers";

interface Props {
  /** Undefined while the first answer loads. */
  options: readonly PriceOption[] | undefined;
  highlighted: string | null;
  onHighlight: (code: string | null) => void;
  onChoose: (code: string) => void;
}

const NO_ARCS = [] as const;

/** The destinations as priced markers; pointing at one lights up its row. */
export function ExploreGlobe({ options, ...props }: Props) {
  const t = useTranslations("explore");
  const format = useFormat();
  const airports = useAirports();
  const list = options ?? [];
  const markers = airports.data
    ? destinationMarkers(list, airports.data.byCode, ({ price }) =>
        format.price(price.amount, price.currency),
      )
    : [];
  return (
    <Globe
      label={t("globe", { count: markers.length })}
      arcs={NO_ARCS}
      markers={markers}
      highlighted={props.highlighted}
      onMarkerSelect={props.onChoose}
      onMarkerHover={props.onHighlight}
      pending={options === undefined || airports.isPending}
    />
  );
}
