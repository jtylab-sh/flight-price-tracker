import { useRef, useState } from "react";
import { Button } from "react-aria-components";
import { useTranslations } from "use-intl";
import { useFormat } from "../../../../app/i18n/useFormat";
import { Icon } from "../../../../ui/Icon";
import { myLocation } from "../../../../ui/icons";
import type { Airport } from "../../airports";
import { locateHere, type LocationFailure } from "../../location";
import {
  NEARBY_RADIUS_KM,
  nearestAirports,
  type Position,
} from "../../nearest";
import { NearbyChoice } from "../NearbyChoice";
import styles from "./index.module.css";

type Step =
  | { name: "idle" }
  | { name: "locating" }
  | { name: "found"; position: Position }
  | { name: "failed"; failure: LocationFailure };

interface Props {
  /** Undefined while the list loads. */
  airports: readonly Airport[] | undefined;
  onAdd: (codes: string[]) => void;
}

/**
 * "Use my location": asks the browser for the position, then offers the
 * airports nearby to confirm. The position never leaves the browser.
 */
export function NearbyAirports({ airports, onAdd }: Props) {
  const t = useTranslations("airports");
  const format = useFormat();
  const [step, setStep] = useState<Step>({ name: "idle" });
  const nearby =
    step.name === "found" && airports
      ? nearestAirports(airports, step.position)
      : undefined;
  const button = useRef<HTMLButtonElement>(null);
  // The list goes away with the focus in it; give the focus back to the button.
  const done = () => {
    setStep({ name: "idle" });
    button.current?.focus();
  };

  const status = () => {
    if (step.name === "failed") return t(`location.${step.failure}`);
    if (step.name !== "found") return "";
    if (!nearby) return t("loading");
    if (nearby.length > 0) return "";
    return t("nearbyNone", { distance: format.distance(NEARBY_RADIUS_KM) });
  };

  return (
    <>
      <Button
        ref={button}
        className={styles.chip}
        isPending={step.name === "locating"}
        onPress={() => {
          setStep({ name: "locating" });
          void locateHere().then((result) => {
            setStep(
              result.ok
                ? { name: "found", position: result.position }
                : { name: "failed", failure: result.failure },
            );
          });
        }}
      >
        <Icon path={myLocation} />
        {step.name === "locating" ? t("locating") : t("useLocation")}
      </Button>
      {/* The answer may come while a list is open: see `Status`. */}
      <p className={styles.message} role="status" data-live-announcer="true">
        {status()}
      </p>
      {nearby && nearby.length > 0 && (
        <NearbyChoice
          nearby={nearby}
          onConfirm={(codes) => {
            onAdd(codes);
            done();
          }}
          onCancel={done}
        />
      )}
    </>
  );
}
