import { ListBoxItem, Text } from "react-aria-components";
import { useFormat } from "../../../../app/i18n/useFormat";
import { useLanguage } from "../../../../app/i18n/useLanguage";
import { cityName, type Airport } from "../../airports";
import styles from "./index.module.css";

interface Props {
  /** The airport's code: the list keys its options by this prop. */
  id: string;
  airport: Airport;
}

/** A search result: code and name, then the city it serves and the country. */
export function AirportOption({ id, airport }: Props) {
  const format = useFormat();
  const { language } = useLanguage();
  const place = [cityName(airport, language), format.region(airport.country)];
  return (
    <ListBoxItem
      id={id}
      textValue={`${airport.code} ${airport.name}`}
      className={styles.option}
    >
      <Text slot="label" className={styles.name}>
        <span className={styles.code}>{airport.code}</span> {airport.name}
      </Text>
      <Text slot="description" className={styles.place}>
        {format.list(place, "unit")}
      </Text>
    </ListBoxItem>
  );
}
