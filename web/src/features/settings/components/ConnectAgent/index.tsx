import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { useTranslations } from "use-intl";
import { CopyField } from "../../../../ui/CopyField";
import { Status } from "../../../../ui/Status";
import { serverInfoQuery } from "../../../trips/queries";
import { claudeCommand } from "../../apiKeys";

const DOCS =
  "https://github.com/jtylab-sh/flight-price-tracker/blob/main/README.md#connect-an-agent";

/** What an agent needs besides a key: where to connect, and how Claude Code does. */
export function ConnectAgent() {
  const t = useTranslations("apiKeys");
  const { data: server } = useQuery(serverInfoQuery);
  const [said, setSaid] = useState<"copied" | "failed" | null>(null);
  // Without a public address, agents connect where the app is open.
  const address = server?.mcpUrl ?? `${window.location.origin}/api/mcp`;
  return (
    <>
      <h3>{t("connect")}</h3>
      <p>
        {t("connectIntro")}{" "}
        <a href={DOCS} target="_blank" rel="noreferrer">
          {t("connectDocs")}
        </a>
      </p>
      <code>{address}</code>
      <CopyField
        label={t("command")}
        value={claudeCommand(address)}
        copyLabel={t("copyCommand")}
        onCopy={setSaid}
      />
      <Status>{said && t(said)}</Status>
    </>
  );
}
