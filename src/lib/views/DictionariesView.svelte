<script lang="ts">
  import { deleteDictionaryEntry, listDictionary } from "../api/dictionaries";
  import type { DictKind, DictionaryRow } from "../api/types";
  import ConfirmModal from "../components/ConfirmModal.svelte";
  import DictionaryListModal from "../components/DictionaryListModal.svelte";
  import DictionaryRows from "../components/DictionaryRows.svelte";
  import EmptyIllustration from "../components/EmptyIllustration.svelte";
  import { t, type MessageKey } from "../i18n/index.svelte";

  interface Props {
    active?: boolean;
    onnotify?: (message: string, kind?: "success" | "error") => void;
  }

  let { active = true, onnotify = () => {} }: Props = $props();

  const kinds: DictKind[] = ["category", "item", "recipient", "supplier"];

  function emptyRows(): Record<DictKind, DictionaryRow[]> {
    return { category: [], item: [], recipient: [], supplier: [] };
  }

  let rowsByKind = $state<Record<DictKind, DictionaryRow[]>>(emptyRows());
  let loading = $state(true);
  let hasLoaded = $state(false);
  let loadError = $state(false);
  let activeKind = $state<DictKind>("category");
  let showAllOpen = $state(false);
  let pendingDelete = $state<{ kind: DictKind; row: DictionaryRow } | null>(null);
  let deleting = $state(false);

  async function load() {
    loading = true;
    try {
      const results = await Promise.all(kinds.map((kind) => listDictionary(kind)));
      const next = emptyRows();
      kinds.forEach((kind, index) => {
        next[kind] = results[index];
      });
      rowsByKind = next;
      hasLoaded = true;
      loadError = false;
    } catch (err) {
      loadError = !hasLoaded;
      onnotify(err instanceof Error ? err.message : String(err), "error");
    } finally {
      loading = false;
    }
  }

  $effect(() => {
    if (active) {
      void load();
    }
  });

  async function refresh(toastKey?: MessageKey) {
    await load();
    if (toastKey) {
      onnotify(t(toastKey), "success");
    }
  }

  function labelFor(kind: DictKind): string {
    if (kind === "category") return t("dictCategories");
    if (kind === "item") return t("dictItems");
    if (kind === "recipient") return t("dictRecipients");
    return t("dictSuppliers");
  }

  const activeRows = $derived(rowsByKind[activeKind]);
  const preview = $derived(activeRows.slice(0, 5));

  function requestDelete(kind: DictKind, row: DictionaryRow) {
    if (kind === "item") {
      return;
    }
    pendingDelete = { kind, row };
  }

  async function confirmDelete() {
    if (!pendingDelete) {
      return;
    }
    const { kind, row } = pendingDelete;
    deleting = true;
    try {
      await deleteDictionaryEntry(kind, row.id);
      pendingDelete = null;
      await load();
      onnotify(t("dictDeletedToast"), "success");
    } catch (err) {
      pendingDelete = null;
      onnotify(err instanceof Error ? err.message : String(err), "error");
    } finally {
      deleting = false;
    }
  }
</script>

<div class="view-page">
  <header class="page-header">
    <div>
      <h1>{t("dictionariesTitle")}</h1>
    </div>
  </header>

  <section class="card dictionary-panel">
    <header class="dictionary-panel-header">
      <div class="segmented" role="group" aria-label={t("dictionariesTitle")}>
        {#each kinds as kind (kind)}
          <button
            type="button"
            class:active={activeKind === kind}
            aria-pressed={activeKind === kind}
            onclick={() => (activeKind = kind)}
          >
            {labelFor(kind)}
          </button>
        {/each}
      </div>
      {#if activeRows.length > 5}
        <button
          type="button"
          class="btn btn-secondary btn-small"
          onclick={() => (showAllOpen = true)}
        >
          {t("commonShowAll")}
        </button>
      {/if}
    </header>

    {#if loading}
      <p class="empty-note" role="status">{t("dictLoading")}</p>
    {:else if loadError && !hasLoaded}
      <div class="empty-state">
        <p class="empty-note" role="alert">{t("commonLoadError")}</p>
        <button type="button" class="btn btn-secondary" onclick={() => void load()}>
          {t("commonRetry")}
        </button>
      </div>
    {:else if activeRows.length === 0}
      <div class="empty-state">
        <EmptyIllustration variant="empty" />
        <h2>{t("dictEmpty")}</h2>
      </div>
    {:else}
      {#key activeKind}
        <DictionaryRows
          kind={activeKind}
          rows={preview}
          ondelete={(row) => requestDelete(activeKind, row)}
          onrefresh={refresh}
        />
      {/key}
    {/if}
  </section>
</div>

{#if showAllOpen}
  <DictionaryListModal
    kind={activeKind}
    title={labelFor(activeKind)}
    rows={activeRows}
    onclose={() => (showAllOpen = false)}
    onrefresh={refresh}
    ondelete={(row) => requestDelete(activeKind, row)}
  />
{/if}

{#if pendingDelete}
  <ConfirmModal
    title={t("dictDeleteTitle", { name: pendingDelete.row.name })}
    message={pendingDelete.row.usage_count > 0
      ? t("dictDeleteConfirm", { count: pendingDelete.row.usage_count })
      : t("dictDeleteConfirmUnused")}
    confirmLabel={t("commonDelete")}
    busy={deleting}
    onconfirm={confirmDelete}
    oncancel={() => (pendingDelete = null)}
  />
{/if}
