import type { SupportedLocale } from "../config/app.config";
import { arMessages } from "./locales/ar";
import { enMessages } from "./locales/en";
import type { LocaleMessages, LocaleMeta } from "./types";

export const locales: LocaleMeta[] = [
  { code: "ar", label: "العربية", dir: "rtl" },
  { code: "en", label: "English", dir: "ltr" },
];

export const messages: Record<SupportedLocale, LocaleMessages> = {
  ar: arMessages,
  en: enMessages,
};

/**
 * Formats ISO-8601 timestamps into human-friendly localized date/time strings
 * using UTF-8 Intl.DateTimeFormat instead of raw ISO strings.
 */
export function formatLocalizedDate(
  iso: string,
  locale: SupportedLocale,
): string {
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) {
    return iso;
  }
  try {
    return new Intl.DateTimeFormat(locale === "ar" ? "ar-SA" : "en-US", {
      dateStyle: "medium",
      timeStyle: "short",
    }).format(date);
  } catch {
    return iso;
  }
}

export type { HistoryMessages, LocaleMessages, LocaleMeta } from "./types";
