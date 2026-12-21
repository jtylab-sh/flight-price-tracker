import type { Language } from "./language";
import type { Messages } from "./messages";

// Types every message key and locale used with use-intl.
declare module "use-intl" {
  interface AppConfig {
    Locale: Language;
    Messages: Messages;
  }
}
