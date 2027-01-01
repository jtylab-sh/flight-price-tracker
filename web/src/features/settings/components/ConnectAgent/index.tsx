import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { useTranslations } from "use-intl";
import { CopyField } from "../../../../ui/CopyField";
import { ExternalLink } from "../../../../ui/ExternalLink";
import { Status } from "../../../../ui/Status";
import { serverInfoQuery } from "../../../trips/queries";
import { claudeCommand, mcpAddress } from "../../apiKeys";

const DOCS =
  "https://github.com/jtylab-sh/flight-price-tracker/blob/main/README.md#connect-an-agent";

/** What an agent needs besides a key: where to connect, and how Claude Code does. */
export function ConnectAgent() {
  const t = useTranslations("apiKeys");
  const { data: server } = useQuery(serverInfoQuery);
  const [said, setSaid] = useState<"copied" | "failed" | null>(null);
  const address = mcpAddress(server, window.location.origin);
  return (
    <>
      <h3>{t("connect")}</h3>
      <p>
        {t("connectIntro")}{" "}
        <ExternalLink href={DOCS}>{t("connectDocs")}</ExternalLink>
      </p>
      <code>{address}</code>
      <CopyField
        label={t("command")}
        value={claudeCommand(address)}
        description={t("commandHint")}
        copyLabel={t("copyCommand")}
        onCopy={setSaid}
      />
      <Status>{said && t(said)}</Status>
    </>
  );
}
