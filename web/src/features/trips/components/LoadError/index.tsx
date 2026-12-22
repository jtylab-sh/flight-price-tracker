import { Button } from "../../../../ui/Button";
import { FormError } from "../../../../ui/FormError";
import styles from "./index.module.css";

interface Props {
  message: string;
  retryLabel: string;
  onRetry: () => void;
}

/** A read that failed, with a way to try it again. */
export function LoadError({ message, retryLabel, onRetry }: Props) {
  return (
    <div className={styles.error}>
      <FormError>{message}</FormError>
      <Button onPress={onRetry}>{retryLabel}</Button>
    </div>
  );
}
