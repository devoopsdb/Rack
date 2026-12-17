<script lang="ts">
  import { save } from "@tauri-apps/plugin-dialog";
  import { exportExcel } from "./lib/api/reports";
  import { setLanguage } from "./lib/api/settings";
  import type { ReportDateRange } from "./lib/api/types";
  import AppVersion from "./lib/components/AppVersion.svelte";
  import LanguageSwitcher from "./lib/components/LanguageSwitcher.svelte";
  import Toast, { type ToastMessage } from "./lib/components/Toast.svelte";
  import UpdaterBanner from "./lib/components/UpdaterBanner.svelte";
  import { todayIso } from "./lib/dates";
  import { getLocale, setLocale, t, type Locale, type MessageKey } from "./lib/i18n/index.svelte";
  import DictionariesView from "./lib/views/DictionariesView.svelte";
  import JournalView from "./lib/views/JournalView.svelte";
  import ReportsView from "./lib/views/ReportsView.svelte";
  import StockView from "./lib/views/StockView.svelte";

  type TabId = "stock" | "journal" | "reports" | "dictionaries";

  const tabs: Array<{ id: TabId; key: MessageKey }> = [
    { id: "stock", key: "navStock" },
    { id: "journal", key: "navJournal" },
    { id: "reports", key: "navReports" },
    { id: "dictionaries", key: "navDictionaries" },
  ];

  let activeTab = $state<TabId>("stock");
  const locale = $derived(getLocale());
  let reportsRange = $state<ReportDateRange>({ kind: "all_time" });
  let reportsInvalid = $state(false);
  let toast = $state<ToastMessage | null>(null);
  let toastId = 0;
  let toastTimer: ReturnType<typeof setTimeout> | null = null;

  function showToast(message: string, kind: "success" | "error" = "success") {
    if (toastTimer) {
      clearTimeout(toastTimer);
    }
    toast = { id: ++toastId, message, kind };
    toastTimer = setTimeout(() => {
      toast = null;
      toastTimer = null;
    }, 4200);
  }

  function dismissToast() {
    if (toastTimer) {
      clearTimeout(toastTimer);
      toastTimer = null;
    }
    toast = null;
  }

  $effect(() => {
    return () => {
      if (toastTimer) {
        clearTimeout(toastTimer);
      }
    };
  });

  async function changeLanguage(next: Locale) {
    try {
      await setLanguage(next);
      setLocale(next);
    } catch (err) {
      showToast(err instanceof Error ? err.message : String(err), "error");
    }
  }

  async function handleExport() {
    if (activeTab === "reports" && reportsInvalid) {
      showToast(t("reportInvalidRange"), "error");
      return;
    }
    const range: ReportDateRange =
      activeTab === "reports" ? reportsRange : { kind: "all_time" };
    try {
      const path = await save({
        defaultPath: `rack_hesabat_${todayIso()}.xlsx`,
        filters: [{ name: "Excel", extensions: ["xlsx"] }],
      });
      if (!path) {
        return;
      }
      const result = await exportExcel(range, path);
      showToast(t("exportSuccessToast", { path: result.file_path }), "success");
    } catch (err) {
      showToast(err instanceof Error ? err.message : t("exportFailedToast"), "error");
    }
  }
</script>

<nav class="app-nav" aria-label={t("appName")}>
  <div class="nav-inner">
    <div class="nav-brand">
      <svg width="24" height="24" viewBox="0 0 256 256" aria-hidden="true">
        <path
          fill="currentColor"
          d="M240 184h-8V57.9l9.67-2.08a8 8 0 1 0-3.35-15.64l-224 48A8 8 0 0 0 16 104a8 8 0 0 0 1.69-.18l6.31-1.35V184h-8a8 8 0 0 0 0 16h224a8 8 0 0 0 0-16m-56 0H72v-16h112Zm0-32H72v-16h112Z"
        />
      </svg>
      <span>{t("appName")}</span>
    </div>
    <div class="nav-tabs" role="tablist" aria-label={t("appName")}>
      {#each tabs as tab (tab.id)}
        <button
          type="button"
          role="tab"
          class="nav-tab"
          class:active={activeTab === tab.id}
          aria-selected={activeTab === tab.id}
          aria-controls={`panel-${tab.id}`}
          onclick={() => (activeTab = tab.id)}
        >
          {t(tab.key)}
        </button>
      {/each}
    </div>
    <div class="nav-right">
      <button type="button" class="btn btn-primary btn-small nav-export" onclick={() => void handleExport()}>
        {t("exportExcel")}
      </button>
      <AppVersion />
      <LanguageSwitcher {locale} onchange={changeLanguage} />
    </div>
  </div>
</nav>

<main class="app-main">
  <div class="view-panel" id="panel-stock" role="tabpanel" hidden={activeTab !== "stock"}>
    <StockView active={activeTab === "stock"} onnotify={showToast} />
  </div>
  <div class="view-panel" id="panel-journal" role="tabpanel" hidden={activeTab !== "journal"}>
    <JournalView active={activeTab === "journal"} onnotify={showToast} />
  </div>
  <div class="view-panel" id="panel-reports" role="tabpanel" hidden={activeTab !== "reports"}>
    <ReportsView
      active={activeTab === "reports"}
      onnotify={showToast}
      onrangereported={(range) => (reportsRange = range)}
      onrangeinvalid={(invalid) => (reportsInvalid = invalid)}
    />
  </div>
  <div class="view-panel" id="panel-dictionaries" role="tabpanel" hidden={activeTab !== "dictionaries"}>
    <DictionariesView active={activeTab === "dictionaries"} onnotify={showToast} />
  </div>
</main>

<Toast {toast} onclose={dismissToast} />
<UpdaterBanner onnotify={(item) => showToast(item.message, item.kind)} />
