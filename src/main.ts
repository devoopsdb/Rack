import "@fontsource/inter/400.css";
import "@fontsource/inter/500.css";
import "@fontsource/inter/600.css";
import "@fontsource/inter/700.css";
import "./app.css";
import { mount } from "svelte";
import App from "./App.svelte";
import { getSettings, setLanguage } from "./lib/api/settings";
import { setLocale, type Locale } from "./lib/i18n/index.svelte";

function isLocale(value: string): value is Locale {
  return value === "az" || value === "ru" || value === "en";
}

async function boot() {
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
  mount(App, { target: document.getElementById("app")! });
}

void boot();
