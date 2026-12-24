<script lang="ts">
  import { searchDictionary } from "../api/dictionaries";
  import { cancelOperation, listOperations } from "../api/operations";
  import type { OperationRecord } from "../api/types";
  import { colorForName } from "../chart";
  import AutocompleteInput from "../components/AutocompleteInput.svelte";
  import ConfirmModal from "../components/ConfirmModal.svelte";
  import DatePicker from "../components/DatePicker.svelte";
  import EmptyIllustration from "../components/EmptyIllustration.svelte";
  import Icon from "../components/Icon.svelte";
  import { splitIssued } from "../dates";
  import { formatNumber, t } from "../i18n/index.svelte";

  interface Props {
    active?: boolean;
    onnotify?: (message: string, kind?: "success" | "error") => void;
  }

  let { active = true, onnotify = () => {} }: Props = $props();

  let searchInput = $state("");
  let debouncedSearch = $state("");
  let kind = $state<"all" | "inflow" | "outflow">("all");
  let fromDate = $state("");
  let toDate = $state("");
  let fromError = $state("");
  let toError = $state("");
  let recipientFilter = $state("");
  let debouncedRecipient = $state("");
  let items = $state<OperationRecord[]>([]);
  let total = $state(0);
  let loading = $state(false);
  let loadingMore = $state(false);
  let hasLoaded = $state(false);
  let loadError = $state(false);
  let cancelTarget = $state<OperationRecord | null>(null);
  let cancelling = $state(false);
  let requestId = 0;

  const filterActive = $derived(
    Boolean(searchInput.trim()) ||
      kind !== "all" ||
      Boolean(fromDate) ||
      Boolean(toDate) ||
      Boolean(recipientFilter.trim()),
  );

  async function loadOperations(reset: boolean) {
    if (fromError || toError || (fromDate && toDate && fromDate > toDate)) {
      return;
    }
    const current = ++requestId;
    if (reset) {
      loading = true;
    } else {
      loadingMore = true;
    }
    try {
      const response = await listOperations({
        search: debouncedSearch || undefined,
        kind: kind === "all" ? undefined : kind,
        from_date: fromDate || undefined,
        to_date: toDate || undefined,
        recipient: debouncedRecipient || undefined,
        limit: 100,
        offset: reset ? 0 : items.length,
      });
      if (current !== requestId) {
        return;
      }
      items = reset ? response.items : [...items, ...response.items];
      total = response.total;
      hasLoaded = true;
      loadError = false;
    } catch (err) {
      if (current === requestId) {
        loadError = !hasLoaded;
        onnotify(err instanceof Error ? err.message : String(err), "error");
      }
    } finally {
      if (current === requestId) {
        loading = false;
        loadingMore = false;
      }
    }
  }

  async function confirmCancel() {
    if (!cancelTarget) {
      return;
    }
    const target = cancelTarget;
    cancelling = true;
    try {
      await cancelOperation(target.id);
      cancelTarget = null;
      onnotify(t("journalCancelToast"), "success");
      await loadOperations(true);
    } catch (err) {
      cancelTarget = null;
      onnotify(err instanceof Error ? err.message : t("journalCancelError"), "error");
    } finally {
      cancelling = false;
    }
  }

  $effect(() => {
    const value = searchInput;
    const timer = setTimeout(() => {
      debouncedSearch = value.trim();
    }, 250);
    return () => clearTimeout(timer);
  });

  $effect(() => {
    const value = recipientFilter;
    const timer = setTimeout(() => {
      debouncedRecipient = value.trim();
    }, 250);
    return () => clearTimeout(timer);
  });

  $effect(() => {
    if (!active) {
      return;
    }
    const deps = [debouncedSearch, kind, fromDate, toDate, debouncedRecipient, fromError, toError];
    void deps;
    if (fromError || toError || (fromDate && toDate && fromDate > toDate)) {
      return;
    }
    void loadOperations(true);
  });
</script>

<div class="view-page">
  <header class="page-header">
    <div>
      <h1>{t("journalTitle")}</h1>
      <p class="page-subtitle">{t("journalTotal", { count: total })}</p>
    </div>
  </header>

  <section class="toolbar card journal-toolbar">
    <div class="search-input-wrap toolbar-search">
      <Icon name="search" size={16} />
      <input
        class="input"
        type="search"
        aria-label={t("journalSearchPlaceholder")}
        placeholder={t("journalSearchPlaceholder")}
        bind:value={searchInput}
      />
    </div>
    <div class="segmented" role="group" aria-label={t("journalType")}>
      {#each [
        { value: "all" as const, label: t("journalTypeAll") },
        { value: "inflow" as const, label: t("typeInflow") },
        { value: "outflow" as const, label: t("typeOutflow") },
      ] as option (option.value)}
        <button
          type="button"
          class:active={kind === option.value}
          aria-pressed={kind === option.value}
          onclick={() => (kind = option.value)}
        >
          {option.label}
        </button>
      {/each}
    </div>
    <div class="date-filter">
      <DatePicker
        bind:value={fromDate}
        bind:error={fromError}
        label={t("journalFrom")}
        allowFuture={true}
        allowClear={true}
      />
    </div>
    <div class="date-filter">
      <DatePicker
        bind:value={toDate}
        bind:error={toError}
        label={t("journalTo")}
        allowFuture={true}
        allowClear={true}
      />
    </div>
    <div class="toolbar-recipient">
      <AutocompleteInput
        bind:value={recipientFilter}
        ariaLabel={t("journalRecipientPlaceholder")}
        placeholder={t("journalRecipientPlaceholder")}
        fetchSuggestions={(query) => searchDictionary("recipient", query)}
      />
    </div>
  </section>

  {#if fromDate && toDate && fromDate > toDate}
    <p class="field-error banner-error" role="alert">{t("journalInvalidDateRange")}</p>
  {/if}

  <section class="card table-card">
    {#if loading && !hasLoaded}
      <p class="empty-note" role="status">{t("loadingState")}</p>
    {:else if loadError && !hasLoaded}
      <div class="empty-state">
        <p class="empty-note" role="alert">{t("commonLoadError")}</p>
        <button type="button" class="btn btn-secondary" onclick={() => void loadOperations(true)}>
          {t("commonRetry")}
        </button>
      </div>
    {:else if items.length === 0}
      <div class="empty-state">
        <EmptyIllustration variant={filterActive ? "nomatch" : "empty"} />
        <h2>{filterActive ? t("journalNoMatchTitle") : t("journalEmptyTitle")}</h2>
        <p>{filterActive ? t("journalNoMatchHint") : t("journalEmptyHint")}</p>
      </div>
    {:else}
      <div class="table-scroll">
        <table class="data-table journal-table">
          <thead>
            <tr>
              <th scope="col">{t("journalDate")}</th>
              <th scope="col">{t("journalTime")}</th>
              <th scope="col">{t("journalType")}</th>
              <th scope="col">{t("journalItems")}</th>
              <th scope="col" class="numeric">{t("journalTotalQty")}</th>
              <th scope="col">{t("journalRecipient")}</th>
              <th scope="col">{t("journalNote")}</th>
              <th scope="col" class="actions-col">{t("commonActions")}</th>
            </tr>
          </thead>
          <tbody>
            {#each items as op (op.id)}
              {@const issued = splitIssued(op.occurred_at)}
              <tr>
                <td class="date-cell">{issued.date}</td>
                <td class="date-cell">{issued.time}</td>
                <td>
                  <span class={`type-badge type-${op.kind}`}>
                    <Icon name={op.kind === "inflow" ? "inflow" : "outflow"} size={14} />
                    {op.kind === "inflow" ? t("typeInflow") : t("typeOutflow")}
                  </span>
                </td>
                <td>
                  <div class="item-chips">
                    {#each op.lines as line, index (index)}
                      <div class="journal-line-item">
                        <span
                          class="line-chip"
                          style={`--cat-color:${colorForName(line.category_name)}`}
                          title={`${line.item_name} — ${line.category_name} × ${line.quantity}${line.supplier_name ? ` · ${line.supplier_name}` : ""}${line.supplier_phone ? ` · ${line.supplier_phone}` : ""}`}
                        >
                          <span class="chip-dot"></span>
                          {t("journalLineChip", { name: line.item_name, qty: line.quantity })}
                        </span>
                        {#if line.supplier_name || line.supplier_phone}
                          <span class="line-supplier">
                            {line.supplier_name ?? "—"}{#if line.supplier_phone}
                              {" · "}{line.supplier_phone}{/if}
                          </span>
                        {/if}
                      </div>
                    {/each}
                  </div>
                </td>
                <td class="numeric">
                  <span class={`signed-qty ${op.kind === "inflow" ? "positive" : "negative"}`}>
                    {op.kind === "inflow" ? "+" : "−"}{formatNumber(op.total_quantity)}
                  </span>
                </td>
                <td>
                  {#if op.recipient_name}
                    <span class="clamp-cell" title={op.recipient_name}>
                      {op.recipient_name}
                    </span>
                    <div class="recipient-meta">
                      <span>{op.recipient_position ?? "—"}</span>
                      <span>{op.recipient_phone ?? "—"}</span>
                    </div>
                  {:else}
                    <span class="clamp-cell">—</span>
                  {/if}
                </td>
                <td>
                  <span class="clamp-cell" title={op.note ?? ""}>{op.note ?? "—"}</span>
                </td>
                <td class="actions-col">
                  <button
                    type="button"
                    class="btn btn-quiet btn-small journal-cancel-btn"
                    aria-label={t("journalCancelAria", { id: op.id })}
                    title={t("journalCancelAria", { id: op.id })}
                    onclick={() => (cancelTarget = op)}
                  >
                    <Icon name="undo" size={14} />
                    {t("journalCancelAction")}
                  </button>
                </td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
      {#if items.length < total}
        <div class="load-more-row">
          <button
            type="button"
            class="btn btn-secondary"
            disabled={loadingMore}
            onclick={() => void loadOperations(false)}
          >
            {loadingMore ? t("commonLoading") : t("journalShowMore")}
          </button>
        </div>
      {/if}
    {/if}
  </section>
</div>

{#if cancelTarget}
  <ConfirmModal
    title={t("journalCancelConfirmTitle")}
    message={t("journalCancelConfirmMessage")}
    confirmLabel={t("journalCancelConfirmAction")}
    busy={cancelling}
    onconfirm={confirmCancel}
    oncancel={() => (cancelTarget = null)}
  />
{/if}
