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
  let locale = $state<Locale>(getLocale());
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
      locale = next;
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
      <svg width="24" height="24" viewBox="0 0 24 24" aria-hidden="true">
        <defs>
          <linearGradient id="brand-gradient" x1="0" y1="0" x2="1" y2="1">
            <stop offset="0%" stop-color="#3157F6" />
            <stop offset="55%" stop-color="#8B5CF6" />
            <stop offset="100%" stop-color="#16A37B" />
          </linearGradient>
        </defs>
        <rect x="5" y="4" width="14" height="11" rx="2.5" fill="url(#brand-gradient)" opacity="0.55" transform="rotate(-8 12 10)" />
        <rect x="5" y="6" width="14" height="11" rx="2.5" fill="url(#brand-gradient)" opacity="0.85" transform="rotate(3 12 12)" />
        <path d="M8.5 12h7M8.5 15h4.5" stroke="#fff" stroke-width="1.5" stroke-linecap="round" />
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
