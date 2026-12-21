import { Form as AriaForm, type FormProps } from "react-aria-components";
import styles from "./index.module.css";

/**
 * A column of fields. Errors show after the first submit and update as the
 * user types; the first invalid field gets focus.
 */
export function Form(props: Omit<FormProps, "className">) {
  return <AriaForm {...props} className={styles.form} />;
}
