import type { Language } from "../../i18n/language";
import { Button } from "../../../ui/Button";
import { MessagePage } from "../MessagePage";

// The catalog itself failed to load, so this one screen carries its own text.
const TEXT = {
  en: {
    title: "The app could not start",
    body: "Check your connection, then reload the page.",
    reload: "Reload",
  },
  it: {
    title: "L'app non è riuscita ad avviarsi",
    body: "Controlla la connessione, poi ricarica la pagina.",
    reload: "Ricarica",
  },
} satisfies Record<Language, Record<string, string>>;

export function StartupError({ language }: { language: Language }) {
  const text = TEXT[language];
  return (
    <MessagePage
      role="alert"
      title={text.title}
      body={text.body}
      action={
        <Button
          onPress={() => {
            window.location.reload();
          }}
        >
          {text.reload}
        </Button>
      }
    />
  );
}
