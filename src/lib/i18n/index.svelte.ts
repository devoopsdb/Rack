import { az, type MessageKey } from "./az";
import { ru } from "./ru";
import { en } from "./en";

export type { MessageKey };
export type Locale = "az" | "ru" | "en";

const dictionaries: Record<Locale, Record<MessageKey, string>> = { az, ru, en };
const tags: Record<Locale, string> = {
  az: "az-AZ",
  ru: "ru-RU",
  en: "en-US",
};

let current = $state<Locale>("az");

export function getLocale(): Locale {
  return current;
}

export function setLocale(locale: Locale): void {
  current = locale;
  if (typeof document !== "undefined") {
    document.documentElement.lang = locale;
  }
}

export function t(key: MessageKey, params?: Record<string, string | number>): string {
  let text: string = dictionaries[current][key] ?? key;
  if (params) {
    for (const [name, value] of Object.entries(params)) {
      text = text.split(`{${name}}`).join(String(value));
    }
  }
  return text;
}

export function plural(count: number, forms: { one: string; few: string; many: string }): string {
  if (current === "az") {
    return forms.many;
  }
  if (current === "en") {
    return count === 1 ? forms.one : forms.many;
  }
  const mod10 = count % 10;
  const mod100 = count % 100;
  if (mod10 === 1 && mod100 !== 11) {
    return forms.one;
  }
  if (mod10 >= 2 && mod10 <= 4 && (mod100 < 12 || mod100 > 14)) {
    return forms.few;
  }
  return forms.many;
}

export function formatNumber(value: number): string {
  return new Intl.NumberFormat(tags[current]).format(value);
}

export function localeTag(): string {
  return tags[current];
}
