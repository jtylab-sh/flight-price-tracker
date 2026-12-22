import {
  Dialog,
  DialogTrigger,
  Heading,
  Modal,
  ModalOverlay,
} from "react-aria-components";
import { useTranslations } from "use-intl";
import { Button } from "../../../../ui/Button";
import { FormError } from "../../../../ui/FormError";
import { Icon } from "../../../../ui/Icon";
import { deleteIcon } from "../../../../ui/icons";
import styles from "./index.module.css";

interface Props {
  isPending: boolean;
  /** Why the last delete failed, shown in the dialog. */
  error: string | null;
  onConfirm: () => void;
}

/** Delete, after a confirmation that names what goes with the trip. */
export function ConfirmDelete({ isPending, error, onConfirm }: Props) {
  const t = useTranslations("trip");
  return (
    <DialogTrigger>
      <Button variant="danger">
        <Icon path={deleteIcon} />
        {t("delete")}
      </Button>
      <ModalOverlay className={styles.overlay} isDismissable>
        <Modal className={styles.modal}>
          <Dialog role="alertdialog" className={styles.dialog}>
            {({ close }) => (
              <>
                <Heading slot="title" className={styles.title}>
                  {t("deleteTitle")}
                </Heading>
                <p>{t("deleteBody")}</p>
                {error && <FormError>{error}</FormError>}
                <div className={styles.actions}>
                  <Button variant="text" onPress={close}>
                    {t("cancel")}
                  </Button>
                  <Button
                    variant="danger"
                    isPending={isPending}
                    onPress={onConfirm}
                  >
                    {t("deleteConfirm")}
                  </Button>
                </div>
              </>
            )}
          </Dialog>
        </Modal>
      </ModalOverlay>
    </DialogTrigger>
  );
}
