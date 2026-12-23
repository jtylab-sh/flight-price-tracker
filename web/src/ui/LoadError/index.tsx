import { focusMain } from "../../app/shell/Shell";
import { Button } from "../Button";
import { FormError } from "../FormError";
import styles from "./index.module.css";

interface Props {
  message: string;
  retryLabel: string;
  onRetry: () => void;
}

/** A read that failed, with a way to try it again, which goes when pressed. */
export function LoadError({ message, retryLabel, onRetry }: Props) {
  return (
    <div className={styles.error}>
      <FormError>{message}</FormError>
      <Button
        onPress={() => {
          focusMain();
          onRetry();
        }}
      >
        {retryLabel}
      </Button>
    </div>
  );
}
