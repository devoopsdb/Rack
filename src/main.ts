import { mount } from "svelte";
import App from "./App.svelte";
import { getSettings, setLanguage } from "./lib/api/settings";
import { setLocale, type Locale } from "./lib/i18n/index.svelte";

function isLocale(value: string): value is Locale {
  return value === "az" || value === "ru" || value === "en";
}

async function syncLocale() {
  let locale: Locale = "az";
  try {
    const snapshot = await getSettings();
    if (isLocale(snapshot.language)) {
      locale = snapshot.language;
    }
    if (snapshot.settings_state !== "ok") {
      try {
        await setLanguage(locale);
      } catch {
        // Keep the default locale if repair fails; the app remains usable.
      }
    }
  } catch {
    locale = "az";
  }
  setLocale(locale);
}

async function boot() {
  await syncLocale();
  document.getElementById("splash")?.remove();
  mount(App, { target: document.getElementById("app")! });
}

void boot();
