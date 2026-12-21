import { useEffect } from "react";
import { useRouteError } from "react-router";
import { useTranslations } from "use-intl";
import { logger } from "../../../lib/logger";
import { Button } from "../../../ui/Button";
import { MessagePage } from "../MessagePage";

/** Shown when a page throws or its code cannot be downloaded. */
export function RouteError() {
  const error = useRouteError();
  const t = useTranslations("errors");

  useEffect(() => {
    logger.error("route failed", { error });
  }, [error]);

  return (
    <MessagePage
      role="alert"
      title={t("title")}
      body={t("body")}
      action={
        <Button
          onPress={() => {
            window.location.reload();
          }}
        >
          {t("reload")}
        </Button>
      }
    />
  );
}
