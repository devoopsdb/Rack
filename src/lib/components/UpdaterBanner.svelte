<script lang="ts">
  import { isTauri } from "@tauri-apps/api/core";
  import { relaunch } from "@tauri-apps/plugin-process";
  import { check, type Update } from "@tauri-apps/plugin-updater";
  import { backupDatabase } from "../api/settings";
  import { t } from "../i18n/index.svelte";

  interface Props {
    onnotify?: (toast: { message: string; kind: "success" | "error" }) => void;
  }

  let { onnotify = () => {} }: Props = $props();

  type Phase = "hidden" | "downloading" | "ready" | "installing";
  let phase = $state<Phase>("hidden");
  let version = $state("");
  let percent = $state<number | null>(null);
  let installing = $state(false);
  let pendingUpdate: Update | null = null;
  let installBusy = false;
  let checkStarted = false;

  $effect(() => {
    if (checkStarted) {
      return;
    }
    checkStarted = true;
    if (!isTauri()) {
      return;
    }
    let cancelled = false;
    void (async () => {
      try {
        const update = await check();
        if (!update || cancelled) {
          return;
        }
        pendingUpdate = update;
        version = update.version;
        phase = "downloading";
        percent = null;
        let downloaded = 0;
        let total: number | undefined;
        await update.download((event) => {
          if (event.event === "Started") {
            total = event.data.contentLength;
            percent = total && total > 0 ? 0 : null;
          } else if (event.event === "Progress") {
            downloaded += event.data.chunkLength;
            if (total && total > 0) {
              percent = Math.min(100, Math.round((downloaded / total) * 100));
            }
          } else if (event.event === "Finished") {
            percent = 100;
          }
        });
        if (!cancelled) {
          phase = "ready";
        }
      } catch (error) {
        if (import.meta.env.DEV) {
          console.debug("Update check failed", error);
        }
        if (!cancelled) {
          phase = "hidden";
        }
      }
    })();
    return () => {
      cancelled = true;
    };
  });

  async function install() {
    if (installBusy || !pendingUpdate) {
      return;
    }
    installBusy = true;
    installing = true;
    phase = "installing";
    let backupDone = false;
    try {
      const backupPath = await backupDatabase();
      backupDone = true;
      onnotify({
        kind: "success",
        message: t("updaterBackupToast", { path: backupPath }),
      });
      await pendingUpdate.install();
      await relaunch();
    } catch (error) {
      if (import.meta.env.DEV) {
        console.debug("Update install failed", error);
      }
      onnotify({
        kind: "error",
        message: backupDone ? t("updaterInstallFailed") : t("updaterBackupFailed"),
      });
      phase = "ready";
    } finally {
      installBusy = false;
      installing = false;
    }
  }
</script>

{#if phase !== "hidden"}
  <aside class="updater-card" aria-live="polite">
    {#if phase === "downloading"}
      <strong>{t("updaterAvailable", { version })}</strong>
      <p class="updater-text">
        {percent === null
          ? t("updaterDownloadingIndeterminate")
          : t("updaterDownloading", { percent })}
      </p>
      <div class="progress-track" class:indeterminate={percent === null}>
        <div
          class="progress-fill"
          style={percent === null ? "" : `width:${percent}%`}
        ></div>
      </div>
    {:else}
      <strong>{t("updaterReady")}</strong>
      <p class="updater-text">{t("updaterAvailable", { version })}</p>
      <div class="updater-actions">
        <button
          type="button"
          class="btn btn-primary btn-small"
          disabled={installing}
          onclick={() => void install()}
        >
          {t("updaterRestart")}
        </button>
        <button
          type="button"
          class="btn btn-secondary btn-small"
          disabled={installing}
          onclick={() => (phase = "hidden")}
        >
          {t("updaterLater")}
        </button>
      </div>
    {/if}
  </aside>
{/if}
