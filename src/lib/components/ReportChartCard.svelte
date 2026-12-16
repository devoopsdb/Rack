<script lang="ts">
  import type { Snippet } from "svelte";
  import { Chart, type ChartConfiguration } from "chart.js";
  import { ensureChartsRegistered } from "../chart";
  import { t } from "../i18n/index.svelte";

  interface Props {
    title: string;
    config: ChartConfiguration | null;
    emptyMessage: string;
    note?: string;
    loading?: boolean;
    errorMessage?: string;
    ariaLabel?: string;
    active?: boolean;
    children?: Snippet;
  }

  let {
    title,
    config,
    emptyMessage,
    note = "",
    loading = false,
    errorMessage = "",
    ariaLabel = "",
    active = true,
    children,
  }: Props = $props();

  let canvasEl = $state<HTMLCanvasElement | null>(null);
  let chart: Chart | null = null;
  const showCanvas = $derived(active && Boolean(config) && !loading && !errorMessage);

  $effect(() => {
    const cfg = config;
    const shouldShow = active && Boolean(cfg) && !loading && !errorMessage;
    if (!shouldShow || !canvasEl || !cfg) {
      if (chart) {
        chart.destroy();
        chart = null;
      }
      return;
    }
    ensureChartsRegistered();
    if (chart) {
      chart.destroy();
      chart = null;
    }
    chart = new Chart(canvasEl, cfg);
    return () => {
      if (chart) {
        chart.destroy();
        chart = null;
      }
    };
  });
</script>

<section class="chart-card">
  <header class="chart-card-header">
    <div>
      <h3>{title}</h3>
      {#if note}
        <p class="chart-note">{note}</p>
      {/if}
    </div>
    {#if children}
      <div class="chart-controls">{@render children()}</div>
    {/if}
  </header>
  {#if loading}
    <div class="chart-empty" role="status">{t("loadingState")}</div>
  {:else if errorMessage}
    <div class="chart-empty error" role="alert">{errorMessage}</div>
  {:else if showCanvas}
    <div class="chart-canvas-wrap" role="img" aria-label={ariaLabel}>
      <canvas bind:this={canvasEl}></canvas>
    </div>
  {:else}
    <div class="chart-empty">{emptyMessage}</div>
  {/if}
</section>
