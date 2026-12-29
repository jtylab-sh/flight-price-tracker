import { QueryClientProvider } from "@tanstack/react-query";
import { RouterProvider } from "react-router/dom";
import { LanguageProvider } from "../i18n/LanguageProvider";
import type { Language } from "../i18n/language";
import type { Messages } from "../i18n/messages";
import { queryClient } from "../queryClient";
import { router } from "../router";
import { KeptPage } from "../session/KeptPage";
import { ThemeProvider } from "../theme/ThemeProvider";

interface Props {
  language: Language;
  messages: Messages;
}

export function App({ language, messages }: Props) {
  return (
    <ThemeProvider>
      <LanguageProvider initialLanguage={language} initialMessages={messages}>
        <QueryClientProvider client={queryClient}>
          <RouterProvider router={router} />
          <KeptPage />
        </QueryClientProvider>
      </LanguageProvider>
    </ThemeProvider>
  );
}
