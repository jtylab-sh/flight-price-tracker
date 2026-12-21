import { useRef, useState, type ReactNode } from "react";
import { I18nProvider } from "react-aria-components";
import { IntlProvider, type IntlError } from "use-intl";
import { logger } from "../../../lib/logger";
import { writeSetting } from "../../../lib/storage";
import { LANGUAGE_STORAGE_KEY, type Language } from "../language";
import { loadMessages, type Messages } from "../messages";
import { LanguageContext } from "../useLanguage";

function reportIntlError(error: IntlError): void {
  logger.warn("message format failed", {
    code: error.code,
    detail: error.originalMessage,
  });
}

interface Props {
  initialLanguage: Language;
  initialMessages: Messages;
  children: ReactNode;
}

/** The active language for our messages (use-intl) and React Aria's own. */
export function LanguageProvider({
  initialLanguage,
  initialMessages,
  children,
}: Props) {
  const [current, setCurrent] = useState({
    language: initialLanguage,
    messages: initialMessages,
  });
  // The last choice wins, even if an earlier catalog arrives after it.
  const requested = useRef(initialLanguage);

  const setLanguage = (language: Language) => {
    requested.current = language;
    loadMessages(language).then(
      (messages) => {
        if (requested.current !== language) return;
        setCurrent({ language, messages });
        document.documentElement.lang = language;
        writeSetting(LANGUAGE_STORAGE_KEY, language);
      },
      (error: unknown) => {
        logger.error("catalog load failed", { language, error });
      },
    );
  };

  return (
    <LanguageContext value={{ language: current.language, setLanguage }}>
      <IntlProvider
        locale={current.language}
        messages={current.messages}
        onError={reportIntlError}
      >
        <I18nProvider locale={current.language}>{children}</I18nProvider>
      </IntlProvider>
    </LanguageContext>
  );
}
