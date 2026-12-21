import type { BrowserContextOptions } from "playwright";
import {
  LANGUAGES,
  LANGUAGE_STORAGE_KEY,
  type Language,
} from "../web/src/app/i18n/language.ts";
import { THEME_STORAGE_KEY, type Theme } from "../web/src/app/theme/theme.ts";
import type { Shot } from "./shots.ts";

const THEMES: Theme[] = ["light", "dark"];

const DEVICES = {
  desktop: { viewport: { width: 1280, height: 800 } },
  phone: {
    viewport: { width: 390, height: 844 },
    isMobile: true,
    hasTouch: true,
  },
} satisfies Record<string, BrowserContextOptions>;
type Device = keyof typeof DEVICES;

export interface Variant {
  theme: Theme;
  language: Language;
  device: Device;
}

export const VARIANTS: Variant[] = THEMES.flatMap((theme) =>
  LANGUAGES.flatMap((language) =>
    (Object.keys(DEVICES) as Device[]).map((device) => ({
      theme,
      language,
      device,
    })),
  ),
);

/** Also gets a full-page picture of every screen. */
export const MAIN_VARIANT: Variant = {
  theme: "light",
  language: "en",
  device: "desktop",
};

export const variantName = ({ theme, language, device }: Variant) =>
  `${theme}.${language}.${device}`;

/** For example `trips-empty.dark.it.phone.png`. */
export const fileName = (shot: Shot, variant: Variant, fullPage = false) =>
  `${shot.name}.${variantName(variant)}${fullPage ? ".full" : ""}.png`;

/** The same every run: fixed size, time zone and motion, no system theme or language leaking in. */
export function contextOptions(variant: Variant): BrowserContextOptions {
  return {
    ...DEVICES[variant.device],
    deviceScaleFactor: 2,
    colorScheme: variant.theme,
    locale: variant.language,
    timezoneId: "UTC",
    reducedMotion: "reduce",
  };
}

/** What the app finds in localStorage: it takes its theme and language from there first. */
export const savedSettings = ({
  theme,
  language,
}: Variant): Record<string, string> => ({
  [THEME_STORAGE_KEY]: theme,
  [LANGUAGE_STORAGE_KEY]: language,
});
