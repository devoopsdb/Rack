<script lang="ts">
  import { untrack } from "svelte";
  import { getReport } from "../api/reports";
  import type { ReportDateRange, ReportPayload } from "../api/types";
  import { buildChartConfig } from "../chart";
  import DatePicker from "../components/DatePicker.svelte";
  import ReportChartCard from "../components/ReportChartCard.svelte";
  import ReportDetailsModal from "../components/ReportDetailsModal.svelte";
  import { formatDisplayDate } from "../dates";
  import { formatNumber, getLocale, t, type MessageKey } from "../i18n/index.svelte";

  type PeriodKind = "all_time" | "today" | "last_7_days" | "last_30_days" | "custom";
  type DetailsKind =
    | "top_issued"
    | "top_received"
    | "top_recipients"
    | "stock_by_category"
    | "dynamics";

  interface DetailColumn {
    key: string;
    label: string;
    numeric?: boolean;
  }
  type DetailRow = Record<string, string | number>;

  interface Props {
    active?: boolean;
    onnotify?: (message: string, kind?: "success" | "error") => void;
    onrangereported?: (range: ReportDateRange) => void;
    onrangeinvalid?: (invalid: boolean) => void;
  }

  let {
    active = true,
    onnotify = () => {},
    onrangereported = () => {},
    onrangeinvalid = () => {},
  }: Props = $props();

  const periodOptions: Array<{ value: PeriodKind; key: MessageKey }> = [
    { value: "all_time", key: "reportPeriodAllTime" },
    { value: "today", key: "reportPeriodToday" },
    { value: "last_7_days", key: "reportPeriodLast7" },
    { value: "last_30_days", key: "reportPeriodLast30" },
    { value: "custom", key: "reportPeriodCustom" },
  ];

  let period = $state<PeriodKind>("all_time");
  let customFrom = $state("");
  let customTo = $state("");
  let fromError = $state("");
  let toError = $state("");
  let customError = $state("");
  let report = $state<ReportPayload | null>(null);
  let loading = $state(false);
  let hasLoaded = $state(false);
  let loadError = $state(false);
  let staleRefresh = $state(false);
  let lastRange = $state<ReportDateRange | null>(null);
  let metricIssued = $state<"units" | "issues">("units");
  let metricRecipients = $state<"units" | "issues">("units");
  let activityMode = $state<"weekday" | "hour">("weekday");
  let detailsKind = $state<DetailsKind | null>(null);

  let requestId = 0;
  let initialized = false;
  let wasActive = false;
  let lastLocale = untrack(() => getLocale());
  let customTimer: ReturnType<typeof setTimeout> | null = null;

  const customInvalid = $derived(
    period === "custom" &&
      (Boolean(fromError) || Boolean(toError) || Boolean(customError)),
  );

  function rangeFor(kind: PeriodKind): ReportDateRange | null {
    if (kind !== "custom") {
      return { kind };
    }
    if (!customFrom || !customTo || fromError || toError || customFrom > customTo) {
      return null;
    }
    return { kind: "custom", from_date: customFrom, to_date: customTo };
  }

  function rangeLabel(range: ReportDateRange | null): string {
    if (!range) {
      return "";
    }
    switch (range.kind) {
      case "all_time":
        return t("reportPeriodAllTime");
      case "today":
        return t("reportPeriodToday");
      case "last_7_days":
        return t("reportPeriodLast7");
      case "last_30_days":
        return t("reportPeriodLast30");
      case "custom":
        return `${formatDisplayDate(range.from_date)} – ${formatDisplayDate(range.to_date)}`;
    }
  }

  async function fetchReport(range: ReportDateRange) {
    const current = ++requestId;
    loading = true;
    try {
      const result = await getReport(range);
      if (current !== requestId) {
        return;
      }
      report = result;
      hasLoaded = true;
      loadError = false;
      staleRefresh = false;
      lastRange = range;
      onrangereported(range);
    } catch (err) {
      if (current !== requestId) {
        return;
      }
      if (hasLoaded && report) {
        staleRefresh = true;
      } else {
        loadError = true;
      }
      onnotify(err instanceof Error ? err.message : String(err), "error");
    } finally {
      if (current === requestId) {
        loading = false;
      }
    }
  }

  function selectPeriod(kind: PeriodKind) {
    period = kind;
    if (kind !== "custom") {
      customError = "";
      void fetchReport({ kind });
    }
  }

  function retry() {
    const range = rangeFor(period) ?? lastRange;
    if (range) {
      void fetchReport(range);
    }
  }

  $effect(() => {
    onrangeinvalid(customInvalid);
  });

  $effect(() => {
    if (period !== "custom") {
      customError = "";
      if (customTimer) {
        clearTimeout(customTimer);
        customTimer = null;
      }
      return;
    }
    const from = customFrom;
    const to = customTo;
    const fromErr = fromError;
    const toErr = toError;
    if (fromErr || toErr) {
      customError = "";
      return;
    }
    if (!from || !to) {
      customError = t("reportInvalidRange");
      return;
    }
    if (from > to) {
      customError = t("reportInvalidRange");
      return;
    }
    customError = "";
    if (customTimer) {
      clearTimeout(customTimer);
    }
    customTimer = setTimeout(() => {
      customTimer = null;
      const range = rangeFor("custom");
      if (range) {
        void fetchReport(range);
      }
    }, 400);
    return () => {
      if (customTimer) {
        clearTimeout(customTimer);
        customTimer = null;
      }
    };
  });

  $effect(() => {
    const isActive = active;
    const locale = getLocale();
    if (!isActive) {
      wasActive = false;
      return;
    }
    if (!initialized) {
      initialized = true;
      wasActive = true;
      lastLocale = locale;
      const range = untrack(() => rangeFor(period)) ?? { kind: "all_time" };
      void fetchReport(range);
      return;
    }
    if (!wasActive) {
      wasActive = true;
      lastLocale = locale;
      const range = untrack(() => rangeFor(period));
      if (range) {
        void fetchReport(range);
      }
      return;
    }
    if (locale !== lastLocale) {
      lastLocale = locale;
      const range = untrack(() => rangeFor(period));
      if (range) {
        void fetchReport(range);
      }
    }
  });

  const topIssuedConfig = $derived(
    report
      ? buildChartConfig("top_issued", report, {
          metric: metricIssued,
          unitsLabel: t("chartMetricUnits"),
          issuesLabel: t("chartMetricIssues"),
        })
      : null,
  );
  const topReceivedConfig = $derived(
    report
      ? buildChartConfig("top_received", report, {
          unitsLabel: t("chartMetricUnits"),
          issuesLabel: t("chartMetricIssues"),
        })
      : null,
  );
  const topRecipientsConfig = $derived(
    report
      ? buildChartConfig("top_recipients", report, {
          metric: metricRecipients,
          unitsLabel: t("chartMetricUnits"),
          issuesLabel: t("chartMetricIssues"),
        })
      : null,
  );
  const stockCategoryConfig = $derived(
    report ? buildChartConfig("stock_by_category", report) : null,
  );
  const dynamicsConfig = $derived(
    report
      ? buildChartConfig("dynamics", report, {
          receivedLabel: t("chartReceived"),
          issuedLabel: t("chartIssued"),
        })
      : null,
  );
  const activityConfig = $derived(
    report
      ? buildChartConfig("activity", report, {
          activity: activityMode,
          unitsLabel: t("chartMetricUnits"),
        })
      : null,
  );

  function topAria(
    title: string,
    rows: Array<{ name: string; units: number; operation_count: number }>,
    metric: "units" | "issues",
  ): string {
    if (rows.length === 0) {
      return title;
    }
    const leader = [...rows].sort((a, b) =>
      metric === "issues"
        ? b.operation_count - a.operation_count
        : b.units - a.units,
    )[0];
    return t("chartAria", { title, count: rows.length, leader: leader.name });
  }

  function recipientAria(): string {
    if (!report || report.top_recipients.length === 0) {
      return t("chartTopRecipients");
    }
    const leader = [...report.top_recipients].sort((a, b) =>
      metricRecipients === "issues"
        ? b.operation_count - a.operation_count
        : b.units - a.units,
    )[0];
    return t("chartAria", {
      title: t("chartTopRecipients"),
      count: report.top_recipients.length,
      leader: leader.name,
    });
  }

  function stockAria(): string {
    if (!report) {
      return t("chartStockCategory");
    }
    const rows = report.stock_by_category.filter((row) => row.units > 0);
    if (rows.length === 0) {
      return t("chartStockCategory");
    }
    const leader = [...rows].sort((a, b) => b.units - a.units)[0];
    return t("chartAria", {
      title: t("chartStockCategory"),
      count: rows.length,
      leader: leader.name,
    });
  }

  function dynamicsAria(): string {
    if (!report || report.dynamics.length === 0) {
      return t("chartDynamics");
    }
    const leader = [...report.dynamics].sort(
      (a, b) =>
        b.received_units + b.issued_units - (a.received_units + a.issued_units),
    )[0];
    return t("chartAria", {
      title: t("chartDynamics"),
      count: report.dynamics.length,
      leader: leader.label,
    });
  }

  function activityAria(): string {
    if (!report) {
      return t("chartActivity");
    }
    const points =
      activityMode === "hour" ? report.hour_activity : report.weekday_activity;
    if (points.length === 0) {
      return t("chartActivity");
    }
    const leader = [...points].sort((a, b) => b.units - a.units)[0];
    return t("chartAria", {
      title: t("chartActivity"),
      count: points.length,
      leader: leader.label,
    });
  }

  function detailsFor(
    kind: DetailsKind,
    payload: ReportPayload,
  ): { title: string; columns: DetailColumn[]; rows: DetailRow[]; totals: DetailRow | null } {
    if (kind === "top_issued" || kind === "top_received") {
      const rows = kind === "top_issued" ? payload.top_issued : payload.top_received;
      return {
        title: kind === "top_issued" ? t("chartTopIssued") : t("chartTopReceived"),
        columns: [
          { key: "name", label: t("chartDetailsItem") },
          { key: "category_name", label: t("chartDetailsCategory") },
          { key: "units", label: t("chartDetailsUnits"), numeric: true },
          { key: "operation_count", label: t("chartDetailsOperations"), numeric: true },
        ],
        rows: rows.map((row) => ({ ...row })),
        totals: {
          units: rows.reduce((sum, row) => sum + row.units, 0),
          operation_count: rows.reduce((sum, row) => sum + row.operation_count, 0),
        },
      };
    }
    if (kind === "top_recipients") {
      const rows = payload.top_recipients;
      return {
        title: t("chartTopRecipients"),
        columns: [
          { key: "name", label: t("chartDetailsRecipient") },
          { key: "units", label: t("chartDetailsUnits"), numeric: true },
          { key: "operation_count", label: t("chartDetailsIssues"), numeric: true },
        ],
        rows: rows.map((row) => ({ ...row })),
        totals: {
          units: rows.reduce((sum, row) => sum + row.units, 0),
          operation_count: rows.reduce((sum, row) => sum + row.operation_count, 0),
        },
      };
    }
    if (kind === "stock_by_category") {
      const rows = payload.stock_by_category;
      return {
        title: t("chartStockCategory"),
        columns: [
          { key: "name", label: t("chartDetailsCategory") },
          { key: "item_count", label: t("chartDetailsItemTypes"), numeric: true },
          { key: "units", label: t("chartDetailsUnits"), numeric: true },
          { key: "current", label: t("chartDetailsCurrent") },
        ],
        rows: rows.map((row) => ({
          name: row.name,
          item_count: row.item_count,
          units: row.units,
          current: row.units > 0 ? t("statusInStock") : t("statusOut"),
        })),
        totals: {
          item_count: rows.reduce((sum, row) => sum + row.item_count, 0),
          units: rows.reduce((sum, row) => sum + row.units, 0),
        },
      };
    }
    const rows = payload.dynamics;
    return {
      title: t("chartDynamics"),
      columns: [
        { key: "label", label: t("fieldDate") },
        { key: "received_units", label: t("chartReceived"), numeric: true },
        { key: "issued_units", label: t("chartIssued"), numeric: true },
      ],
      rows: rows.map((row) => ({
        label: row.label,
        received_units: row.received_units,
        issued_units: row.issued_units,
      })),
      totals: {
        received_units: rows.reduce((sum, row) => sum + row.received_units, 0),
        issued_units: rows.reduce((sum, row) => sum + row.issued_units, 0),
      },
    };
  }

  const netChange = $derived.by(() => {
    if (!report) {
      return "0";
    }
    const net = report.kpi.received_units - report.kpi.issued_units;
    if (net > 0) {
      return `+${formatNumber(net)}`;
    }
    if (net < 0) {
      return `−${formatNumber(Math.abs(net))}`;
    }
    return "0";
  });
</script>

<div class="view-page reports-page">
  <header class="page-header">
    <div>
      <h1>{t("reportsTitle")}</h1>
    </div>
    {#if loading}
      <span class="updating-indicator" role="status">{t("reportUpdating")}</span>
    {/if}
  </header>

  <div class="period-row">
    <div class="segmented" role="group" aria-label={t("reportsTitle")}>
      {#each periodOptions as option (option.value)}
        <button
          type="button"
          class:active={period === option.value}
          aria-pressed={period === option.value}
          onclick={() => selectPeriod(option.value)}
        >
          {t(option.key)}
        </button>
      {/each}
    </div>
  </div>

  {#if period === "custom"}
    <section class="card custom-range">
      <div class="field">
        <span class="field-label">{t("journalFrom")}</span>
        <DatePicker
          bind:value={customFrom}
          bind:error={fromError}
          label={t("journalFrom")}
          allowFuture={false}
          allowClear={false}
        />
      </div>
      <div class="field">
        <span class="field-label">{t("journalTo")}</span>
        <DatePicker
          bind:value={customTo}
          bind:error={toError}
          label={t("journalTo")}
          allowFuture={false}
          allowClear={false}
        />
      </div>
      {#if customError}
        <p class="field-error" role="alert">{customError}</p>
      {/if}
    </section>
  {/if}

  {#if loadError && !report}
    <div class="banner error" role="alert">
      <span>{t("reportLoadError")}</span>
      <button type="button" class="btn btn-secondary btn-small" onclick={retry}>
        {t("commonRetry")}
      </button>
    </div>
  {/if}
  {#if staleRefresh && report}
    <div class="banner warning" role="alert">
      <span>{t("reportRefreshError")}</span>
      <button type="button" class="btn btn-secondary btn-small" onclick={retry}>
        {t("commonRetry")}
      </button>
    </div>
  {/if}
  {#if customInvalid && report}
    <div class="banner warning" role="status">
      <span>{t("reportStalePeriod", { range: rangeLabel(lastRange) })}</span>
    </div>
  {/if}

  <section class="kpi-panel" aria-label={t("reportsTitle")}>
    {#if report}
      <div class="kpi-grid">
        <article class="kpi-tile">
          <span class="kpi-dot kpi-indigo"></span>
          <p class="kpi-label">{t("reportKpiStockOnHandUnit")}</p>
          <p class="kpi-value">{formatNumber(report.kpi.stock_on_hand)}</p>
          <p class="kpi-sublabel">{t("reportKpiNetChange", { value: netChange })}</p>
        </article>
        <article class="kpi-tile">
          <span class="kpi-dot kpi-emerald"></span>
          <p class="kpi-label">{t("reportKpiReceivedUnit")}</p>
          <p class="kpi-value">{formatNumber(report.kpi.received_units)}</p>
        </article>
        <article class="kpi-tile">
          <span class="kpi-dot kpi-rose"></span>
          <p class="kpi-label">{t("reportKpiIssuedUnit")}</p>
          <p class="kpi-value">{formatNumber(report.kpi.issued_units)}</p>
        </article>
        <article class="kpi-tile">
          <span class="kpi-dot kpi-teal"></span>
          <p class="kpi-label">{t("reportKpiOperations")}</p>
          <p class="kpi-value">{formatNumber(report.kpi.operation_count)}</p>
        </article>
        <article class="kpi-tile">
          <span class="kpi-dot kpi-amber"></span>
          <p class="kpi-label">{t("reportKpiRecipients")}</p>
          <p class="kpi-value">{formatNumber(report.kpi.unique_recipients)}</p>
        </article>
        <article class="kpi-tile">
          <span class="kpi-dot kpi-sky"></span>
          <p class="kpi-label">{t("reportKpiOutOfStock")}</p>
          <p class="kpi-value">{formatNumber(report.kpi.out_of_stock_items)}</p>
        </article>
      </div>
    {:else}
      <p class="kpi-placeholder" role="status">
        {loading ? t("loadingState") : t("reportLoadError")}
      </p>
    {/if}
  </section>

  <div class="charts-grid">
    <ReportChartCard
      title={t("chartTopIssued")}
      config={topIssuedConfig}
      emptyMessage={t("chartEmptyIssued")}
      loading={loading && !report}
      errorMessage={loadError && !report ? t("reportLoadError") : ""}
      ariaLabel={report ? topAria(t("chartTopIssued"), report.top_issued, metricIssued) : ""}
      {active}
    >
      <div class="segmented small">
        <button
          type="button"
          class:active={metricIssued === "units"}
          aria-pressed={metricIssued === "units"}
          onclick={() => (metricIssued = "units")}
        >
          {t("chartMetricUnits")}
        </button>
        <button
          type="button"
          class:active={metricIssued === "issues"}
          aria-pressed={metricIssued === "issues"}
          onclick={() => (metricIssued = "issues")}
        >
          {t("chartMetricIssues")}
        </button>
      </div>
      {#if report && report.top_issued.length > 0}
        <button
          type="button"
          class="btn btn-secondary btn-small"
          onclick={() => (detailsKind = "top_issued")}
        >
          {t("chartShowAll", { count: report.top_issued.length })}
        </button>
      {/if}
    </ReportChartCard>

    <ReportChartCard
      title={t("chartTopReceived")}
      config={topReceivedConfig}
      emptyMessage={t("chartEmptyReceived")}
      loading={loading && !report}
      errorMessage={loadError && !report ? t("reportLoadError") : ""}
      ariaLabel={report ? topAria(t("chartTopReceived"), report.top_received, "units") : ""}
      {active}
    >
      {#if report && report.top_received.length > 0}
        <button
          type="button"
          class="btn btn-secondary btn-small"
          onclick={() => (detailsKind = "top_received")}
        >
          {t("chartShowAll", { count: report.top_received.length })}
        </button>
      {/if}
    </ReportChartCard>

    <ReportChartCard
      title={t("chartTopRecipients")}
      config={topRecipientsConfig}
      emptyMessage={t("chartEmptyRecipients")}
      loading={loading && !report}
      errorMessage={loadError && !report ? t("reportLoadError") : ""}
      ariaLabel={recipientAria()}
      {active}
    >
      <div class="segmented small">
        <button
          type="button"
          class:active={metricRecipients === "units"}
          aria-pressed={metricRecipients === "units"}
          onclick={() => (metricRecipients = "units")}
        >
          {t("chartMetricUnits")}
        </button>
        <button
          type="button"
          class:active={metricRecipients === "issues"}
          aria-pressed={metricRecipients === "issues"}
          onclick={() => (metricRecipients = "issues")}
        >
          {t("chartMetricIssues")}
        </button>
      </div>
      {#if report && report.top_recipients.length > 0}
        <button
          type="button"
          class="btn btn-secondary btn-small"
          onclick={() => (detailsKind = "top_recipients")}
        >
          {t("chartShowAll", { count: report.top_recipients.length })}
        </button>
      {/if}
    </ReportChartCard>

    <ReportChartCard
      title={t("chartStockCategory")}
      config={stockCategoryConfig}
      emptyMessage={t("chartEmptyStock")}
      loading={loading && !report}
      errorMessage={loadError && !report ? t("reportLoadError") : ""}
      ariaLabel={stockAria()}
      {active}
    >
      {#if report && report.stock_by_category.length > 0}
        <button
          type="button"
          class="btn btn-secondary btn-small"
          onclick={() => (detailsKind = "stock_by_category")}
        >
          {t("chartShowAll", { count: report.stock_by_category.length })}
        </button>
      {/if}
    </ReportChartCard>

    <ReportChartCard
      title={t("chartDynamics")}
      config={dynamicsConfig}
      emptyMessage={t("chartEmptyDynamics")}
      note={report
        ? report.dynamics_granularity === "day"
          ? t("chartByDay")
          : t("chartByMonth")
        : ""}
      loading={loading && !report}
      errorMessage={loadError && !report ? t("reportLoadError") : ""}
      ariaLabel={dynamicsAria()}
      {active}
    >
      {#if report && report.dynamics.length > 0}
        <button
          type="button"
          class="btn btn-secondary btn-small"
          onclick={() => (detailsKind = "dynamics")}
        >
          {t("chartShowAll", { count: report.dynamics.length })}
        </button>
      {/if}
    </ReportChartCard>

    <ReportChartCard
      title={t("chartActivity")}
      config={activityConfig}
      emptyMessage={t("chartEmptyActivity")}
      loading={loading && !report}
      errorMessage={loadError && !report ? t("reportLoadError") : ""}
      ariaLabel={activityAria()}
      {active}
    >
      <div class="segmented small">
        <button
          type="button"
          class:active={activityMode === "weekday"}
          aria-pressed={activityMode === "weekday"}
          onclick={() => (activityMode = "weekday")}
        >
          {t("chartDaysOfWeek")}
        </button>
        <button
          type="button"
          class:active={activityMode === "hour"}
          aria-pressed={activityMode === "hour"}
          onclick={() => (activityMode = "hour")}
        >
          {t("chartHoursOfDay")}
        </button>
      </div>
    </ReportChartCard>
  </div>
</div>

{#if detailsKind && report}
  {@const details = detailsFor(detailsKind, report)}
  <ReportDetailsModal
    title={details.title}
    subtitle={rangeLabel(lastRange)}
    columns={details.columns}
    rows={details.rows}
    totals={details.totals}
    onclose={() => (detailsKind = null)}
  />
{/if}
