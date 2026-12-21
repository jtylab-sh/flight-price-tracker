import { Button as AriaButton, type ButtonProps } from "react-aria-components";
import styles from "./index.module.css";

/** Material 3 filled button. */
export function Button(props: Omit<ButtonProps, "className">) {
  return <AriaButton {...props} className={styles.button} />;
}
