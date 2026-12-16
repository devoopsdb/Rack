<script lang="ts">
  import { listDictionary } from "../api/dictionaries";
  import { deleteItem, listStock } from "../api/stock";
  import type {
    DictionaryRow,
    StockItem,
    StockListResponse,
    StockSort,
    StockStatus,
    StockStatusFilter,
  } from "../api/types";
  import { colorForName } from "../chart";
  import ConfirmModal from "../components/ConfirmModal.svelte";
  import EmptyIllustration from "../components/EmptyIllustration.svelte";
  import Icon from "../components/Icon.svelte";
  import IssueModal from "../components/IssueModal.svelte";
  import ItemModal from "../components/ItemModal.svelte";
  import ItemThumb from "../components/ItemThumb.svelte";
  import ReplenishModal from "../components/ReplenishModal.svelte";
  import { formatDisplayDate } from "../dates";
  import { formatNumber, t } from "../i18n/index.svelte";

  interface Props {
    active?: boolean;
    onnotify?: (message: string, kind?: "success" | "error") => void;
  }

  let { active = true, onnotify = () => {} }: Props = $props();

  type ModalState =
    | { type: "item"; item: StockItem | null }
    | { type: "issue"; itemIds: number[] }
    | { type: "replenish"; item: StockItem }
    | { type: "delete"; item: StockItem };

  let searchInput = $state("");
  let debouncedSearch = $state("");
  let categoryId = $state<number | "all">("all");
  let status = $state<StockStatusFilter>("all");
  let sort = $state<StockSort>("name_asc");
  let categories = $state<DictionaryRow[]>([]);
  let stock = $state<StockListResponse>({
    items: [],
    total: 0,
    summary: {
      item_count: 0,
      total_units: 0,
      low_stock_count: 0,
      out_of_stock_count: 0,
      low_stock_threshold: 5,
    },
  });
  let loading = $state(true);
  let hasLoaded = $state(false);
  let loadError = $state(false);
  let selectedIds = $state<number[]>([]);
  let modal = $state<ModalState | null>(null);
  let deleting = $state(false);
  let requestId = 0;

  const eligibleIds = $derived(
    stock.items.filter((item) => item.current_balance > 0).map((item) => item.id),
  );
  const allSelected = $derived(
    eligibleIds.length > 0 && eligibleIds.every((id) => selectedIds.includes(id)),
  );
  const selectedItems = $derived(
    stock.items.filter(
      (item) => selectedIds.includes(item.id) && item.current_balance > 0,
    ),
  );
  const issueItems = $derived.by(() => {
    if (!modal || modal.type !== "issue") {
      return [];
    }
    const ids = modal.itemIds;
    return stock.items.filter((item) => ids.includes(item.id));
  });

  async function loadStock() {
    const current = ++requestId;
    loading = true;
    try {
      const response = await listStock({
        search: debouncedSearch || undefined,
        category_id: typeof categoryId === "number" ? categoryId : undefined,
        status,
        sort,
      });
      if (current !== requestId) {
        return;
      }
      stock = response;
      hasLoaded = true;
      loadError = false;
      selectedIds = selectedIds.filter((id) =>
        response.items.some((item) => item.id === id && item.current_balance > 0),
      );
    } catch (err) {
      if (current !== requestId) {
        return;
      }
      loadError = !hasLoaded;
      onnotify(err instanceof Error ? err.message : String(err), "error");
    } finally {
      if (current === requestId) {
        loading = false;
      }
    }
  }

  async function loadCategories() {
    try {
      categories = await listDictionary("category");
    } catch {
      // Category suggestions are optional; stock data errors are surfaced by loadStock.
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
    if (!active) {
      return;
    }
    const deps = [debouncedSearch, categoryId, status, sort];
    void deps;
    void loadStock();
  });

  $effect(() => {
    if (active) {
      void loadCategories();
    }
  });

  function toggleRow(item: StockItem) {
    if (item.current_balance <= 0) {
      return;
    }
    if (selectedIds.includes(item.id)) {
      selectedIds = selectedIds.filter((id) => id !== item.id);
    } else {
      selectedIds = [...selectedIds, item.id];
    }
  }

  function toggleAll() {
    const set = new Set(selectedIds);
    if (allSelected) {
      for (const id of eligibleIds) {
        set.delete(id);
      }
    } else {
      for (const id of eligibleIds) {
        set.add(id);
      }
    }
    selectedIds = [...set];
  }

  function clearFilters() {
    searchInput = "";
    debouncedSearch = "";
    categoryId = "all";
    status = "all";
    sort = "name_asc";
  }

  function statusLabel(value: StockStatus): string {
    if (value === "in_stock") {
      return t("statusInStock");
    }
    if (value === "low") {
      return t("statusLow");
    }
    return t("statusOut");
  }

  function openIssue(item: StockItem) {
    if (item.current_balance <= 0) {
      return;
    }
    modal = { type: "issue", itemIds: [item.id] };
  }

  function openBulkIssue() {
    const ids = selectedItems.map((item) => item.id);
    if (ids.length === 0) {
      return;
    }
    modal = { type: "issue", itemIds: ids };
  }

  function handleItemSaved(
    messageKey:
      | "itemModalAddedToast"
      | "itemModalSavedToast"
      | "itemModalQuantityAddedToast",
  ) {
    modal = null;
    onnotify(t(messageKey), "success");
    void loadStock();
    void loadCategories();
  }

  function handleIssueSuccess() {
    modal = null;
    selectedIds = [];
    onnotify(t("issueModalToast"), "success");
    void loadStock();
  }

  function handleReplenishSuccess() {
    modal = null;
    onnotify(t("replenishModalToast"), "success");
    void loadStock();
  }

  async function confirmDelete() {
    if (!modal || modal.type !== "delete") {
      return;
    }
    const item = modal.item;
    deleting = true;
    try {
      await deleteItem(item.id);
      modal = null;
      await Promise.all([loadStock(), loadCategories()]);
      onnotify(t("itemDeletedToast"), "success");
    } catch (err) {
      modal = null;
      onnotify(err instanceof Error ? err.message : String(err), "error");
    } finally {
      deleting = false;
    }
  }
</script>

<div class="view-page">
  <header class="page-header">
    <div>
      <h1>{t("stockTitle")}</h1>
      <p class="page-subtitle">
        {t("stockSubtitle", {
          filtered: stock.total,
          total: stock.summary.item_count,
          units: formatNumber(stock.summary.total_units),
        })}
      </p>
    </div>
    <button type="button" class="btn btn-primary" onclick={() => (modal = { type: "item", item: null })}>
      <Icon name="plus" size={18} />
      {t("itemModalAddTitle")}
    </button>
  </header>

  <section class="summary-strip" aria-label={t("stockTitle")}>
    <article class="stat-card stat-indigo">
      <span class="stat-icon"><Icon name="package" size={20} /></span>
      <div>
        <p class="stat-label">{t("stockSummaryItems")}</p>
        <p class="stat-value">{formatNumber(stock.summary.item_count)}</p>
      </div>
    </article>
    <article class="stat-card stat-emerald">
      <span class="stat-icon"><Icon name="box" size={20} /></span>
      <div>
        <p class="stat-label">{t("stockSummaryUnits")}</p>
        <p class="stat-value">{formatNumber(stock.summary.total_units)}</p>
      </div>
    </article>
    <article class="stat-card stat-amber">
      <span class="stat-icon"><Icon name="warning" size={20} /></span>
      <div>
        <p class="stat-label">{t("stockSummaryLow")}</p>
        <p class="stat-value">{formatNumber(stock.summary.low_stock_count)}</p>
      </div>
    </article>
    <article class="stat-card stat-rose">
      <span class="stat-icon"><Icon name="sparkle" size={20} /></span>
      <div>
        <p class="stat-label">{t("stockSummaryOut")}</p>
        <p class="stat-value">{formatNumber(stock.summary.out_of_stock_count)}</p>
      </div>
    </article>
  </section>

  <section class="toolbar card">
    <div class="search-input-wrap toolbar-search">
      <Icon name="search" size={16} />
      <input
        class="input"
        type="search"
        aria-label={t("stockSearchPlaceholder")}
        placeholder={t("stockSearchPlaceholder")}
        bind:value={searchInput}
      />
    </div>
    <label class="sr-only" for="stock-category-filter">{t("stockAllCategories")}</label>
    <select id="stock-category-filter" class="input select" bind:value={categoryId}>
      <option value="all">{t("stockAllCategories")}</option>
      {#each categories as category (category.id)}
        <option value={category.id}>{category.name}</option>
      {/each}
    </select>
    <div class="segmented" role="group" aria-label={t("stockColStock")}>
      {#each [
        { value: "all" as const, key: "stockStatusAll" as const },
        { value: "in_stock" as const, key: "statusInStock" as const },
        { value: "low" as const, key: "statusLow" as const },
        { value: "out" as const, key: "statusOut" as const },
      ] as option (option.value)}
        <button
          type="button"
          class:active={status === option.value}
          aria-pressed={status === option.value}
          onclick={() => (status = option.value)}
        >
          {t(option.key)}
        </button>
      {/each}
    </div>
    <label class="sr-only" for="stock-sort">{t("stockSortLabel")}</label>
    <select id="stock-sort" class="input select" bind:value={sort}>
      <option value="name_asc">{t("stockSortNameAsc")}</option>
      <option value="name_desc">{t("stockSortNameDesc")}</option>
      <option value="stock_desc">{t("stockSortStockDesc")}</option>
      <option value="stock_asc">{t("stockSortStockAsc")}</option>
      <option value="newest">{t("stockSortNewest")}</option>
      <option value="oldest">{t("stockSortOldest")}</option>
    </select>
  </section>

  <section class="card table-card">
    {#if loading && !hasLoaded}
      <p class="empty-note" role="status">{t("loadingState")}</p>
    {:else if loadError && !hasLoaded}
      <div class="empty-state">
        <p class="empty-note" role="alert">{t("commonLoadError")}</p>
        <button type="button" class="btn btn-secondary" onclick={() => void loadStock()}>
          {t("commonRetry")}
        </button>
      </div>
    {:else if stock.items.length === 0 && stock.summary.item_count === 0}
      <div class="empty-state">
        <EmptyIllustration variant="empty" />
        <h2>{t("stockEmptyTitle")}</h2>
        <p>{t("stockEmptyHint")}</p>
        <button type="button" class="btn btn-primary" onclick={() => (modal = { type: "item", item: null })}>
          {t("stockAddFirst")}
        </button>
      </div>
    {:else if stock.items.length === 0}
      <div class="empty-state">
        <EmptyIllustration variant="nomatch" />
        <h2>{t("stockNoMatchTitle")}</h2>
        <p>{t("stockNoMatchHint")}</p>
        <button type="button" class="btn btn-secondary" onclick={clearFilters}>
          {t("commonClear")}
        </button>
      </div>
    {:else}
      <div class="table-scroll">
        <table class="data-table stock-table">
          <thead>
            <tr>
              <th scope="col" class="check-col">
                <input
                  type="checkbox"
                  aria-label={t("stockSelectAll")}
                  checked={allSelected}
                  disabled={eligibleIds.length === 0}
                  onchange={toggleAll}
                />
              </th>
              <th scope="col">{t("stockColItem")}</th>
              <th scope="col">{t("stockColCategory")}</th>
              <th scope="col" class="numeric">{t("stockColStock")}</th>
              <th scope="col">{t("stockColAdded")}</th>
              <th scope="col" class="actions-col">{t("commonActions")}</th>
            </tr>
          </thead>
          <tbody>
            {#each stock.items as item (item.id)}
              <tr>
                <td class="check-col">
                  <input
                    type="checkbox"
                    aria-label={`${t("stockSelectRow")} ${item.name}`}
                    checked={selectedIds.includes(item.id)}
                    disabled={item.current_balance <= 0}
                    title={item.current_balance <= 0 ? t("stockIssueDisabled") : undefined}
                    onchange={() => toggleRow(item)}
                  />
                </td>
                <td>
                  <div class="item-cell">
                    <ItemThumb imageFile={item.image_file} size={42} name={item.name} />
                    <span class="item-name">{item.name}</span>
                  </div>
                </td>
                <td>
                  <span class="category-chip" style={`--cat-color:${colorForName(item.category_name)}`}>
                    <span class="chip-dot"></span>
                    <span class="chip-text">{item.category_name}</span>
                  </span>
                </td>
                <td class="numeric stock-cell">
                  <div class="stock-value">
                    <strong>{formatNumber(item.current_balance)}</strong>
                    <span class="muted">{t("commonPcs")}</span>
                  </div>
                  <span class={`status-badge status-${item.status}`}>
                    <span class="status-dot"></span>
                    {statusLabel(item.status)}
                  </span>
                </td>
                <td class="date-cell">{formatDisplayDate(item.created_at)}</td>
                <td class="actions-col">
                  <div class="row-actions">
                    <button
                      type="button"
                      class="icon-btn"
                      aria-label={`${t("commonReplenish")} ${item.name}`}
                      title={t("commonReplenish")}
                      onclick={() => (modal = { type: "replenish", item })}
                    >
                      <Icon name="plus" size={16} />
                    </button>
                    <button
                      type="button"
                      class="icon-btn primary"
                      aria-label={`${t("commonIssue")} ${item.name}`}
                      title={item.current_balance <= 0 ? t("stockIssueDisabled") : t("commonIssue")}
                      disabled={item.current_balance <= 0}
                      onclick={() => openIssue(item)}
                    >
                      <Icon name="minus" size={16} />
                    </button>
                    <button
                      type="button"
                      class="icon-btn"
                      aria-label={`${t("commonEdit")} ${item.name}`}
                      title={t("commonEdit")}
                      onclick={() => (modal = { type: "item", item })}
                    >
                      <Icon name="edit" size={16} />
                    </button>
                    <button
                      type="button"
                      class="icon-btn danger"
                      aria-label={`${t("commonDelete")} ${item.name}`}
                      title={t("commonDelete")}
                      onclick={() => (modal = { type: "delete", item })}
                    >
                      <Icon name="trash" size={16} />
                    </button>
                  </div>
                </td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
    {/if}
  </section>

  {#if selectedItems.length > 0}
    <div class="bulk-bar">
      <span>{t("stockSelected", { count: selectedItems.length })}</span>
      <button type="button" class="btn btn-quiet btn-small" onclick={() => (selectedIds = [])}>
        {t("commonClearSelection")}
      </button>
      <button type="button" class="btn btn-primary btn-small" onclick={openBulkIssue}>
        {t("stockIssueSelected", { count: selectedItems.length })}
      </button>
    </div>
  {/if}
</div>

{#if modal && modal.type === "item"}
  <ItemModal item={modal.item} onclose={() => (modal = null)} onsaved={handleItemSaved} />
{/if}
{#if modal && modal.type === "issue"}
  <IssueModal
    items={issueItems}
    onclose={() => (modal = null)}
    onsuccess={handleIssueSuccess}
    onrefresh={() => void loadStock()}
  />
{/if}
{#if modal && modal.type === "replenish"}
  <ReplenishModal
    item={modal.item}
    onclose={() => (modal = null)}
    onsuccess={handleReplenishSuccess}
  />
{/if}
{#if modal && modal.type === "delete"}
  <ConfirmModal
    title={t("itemDeleteTitle", { name: modal.item.name })}
    message={t("itemDeleteMessage")}
    confirmLabel={t("commonDelete")}
    busy={deleting}
    onconfirm={confirmDelete}
    oncancel={() => (modal = null)}
  />
{/if}
