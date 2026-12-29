import "@fontsource-variable/roboto-flex/wght.css";
import "virtual:color-tokens.css";
import "./app/styles/tokens.css";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./app/App";
import { detectLanguage, LANGUAGE_STORAGE_KEY } from "./app/i18n/language";
import { loadMessages } from "./app/i18n/messages";
import { startAgain } from "./app/session/kept";
import { StartupError } from "./app/shell/StartupError";
import { logger } from "./lib/logger";
import { readSetting } from "./lib/storage";
// After the components: its focus ring wins over their `outline: none`.
import "./app/styles/global.css";

const rootElement = document.getElementById("root");
if (!rootElement) throw new Error("no #root element");
const root = createRoot(rootElement);

// Importing the router above already started loading the first page's code;
// the catalog downloads alongside it.
const language = detectLanguage(
  readSetting(LANGUAGE_STORAGE_KEY),
  navigator.languages,
);
document.documentElement.lang = language;

try {
  const messages = await loadMessages(language);
  root.render(
    <StrictMode>
      <App language={language} messages={messages} />
    </StrictMode>,
  );
} catch (error) {
  logger.error("catalog load failed", { language, error });
  root.render(<StartupError language={language} />);
  startAgain();
}
