import { useState } from "react";
import {
  Dialog,
  DialogTrigger,
  Heading,
  Modal,
  ModalOverlay,
  Text,
} from "react-aria-components";
import { Button } from "../Button";
import { FormError } from "../FormError";
import { Icon } from "../Icon";
import { deleteIcon } from "../icons";
import styles from "./index.module.css";

interface Props {
  /** The texts: the button, the dialog's title and body, its two actions. */
  label: string;
  /** The button's name for screen readers when `label` alone is ambiguous, as in a list. */
  accessibleLabel?: string;
  title: string;
  body: string;
  confirmLabel: string;
  cancelLabel: string;
  isPending: boolean;
  /** Why the last delete failed: shown in the dialog, or beside the button once it is closed. */
  error: string | null;
  onConfirm: () => void;
}

/** A delete, after a confirmation that says what goes with it. */
export function ConfirmDialog({
  label,
  accessibleLabel,
  title,
  body,
  confirmLabel,
  cancelLabel,
  isPending,
  error,
  onConfirm,
}: Props) {
  // A refusal belongs to the opening of the dialog it was given in. Asked only
  // once the request runs: until then `error` is still that of the last one.
  const [asked, setAsked] = useState(false);
  const [open, setOpen] = useState(false);
  if (open && isPending && !asked) setAsked(true);
  const failure = asked && error && <FormError>{error}</FormError>;
  return (
    <>
      <DialogTrigger
        onOpenChange={(opens) => {
          setOpen(opens);
          // Closed on a request still running, its refusal is yet to come.
          setAsked(!opens && asked && !error);
        }}
      >
        <Button variant="danger" aria-label={accessibleLabel}>
          <Icon path={deleteIcon} />
          {label}
        </Button>
        <ModalOverlay className={styles.overlay} isDismissable>
          <Modal className={styles.modal}>
            <Dialog role="alertdialog" className={styles.dialog}>
              {({ close }) => (
                <>
                  <Heading slot="title" className={styles.title}>
                    {title}
                  </Heading>
                  <Text slot="description" elementType="p">
                    {body}
                  </Text>
                  {failure}
                  <div className={styles.actions}>
                    <Button variant="text" onPress={close}>
                      {cancelLabel}
                    </Button>
                    <Button
                      variant="danger"
                      isPending={isPending}
                      onPress={onConfirm}
                    >
                      {confirmLabel}
                    </Button>
                  </div>
                </>
              )}
            </Dialog>
          </Modal>
        </ModalOverlay>
      </DialogTrigger>
      {!open && failure}
    </>
  );
}
