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

  let categories = $state<DictionaryRow[]>([]);
  let recipients = $state<DictionaryRow[]>([]);
  let loading = $state(true);
  let activeKind = $state<DictKind>("category");
  let showAllOpen = $state(false);
  let pendingDelete = $state<{ kind: DictKind; row: DictionaryRow } | null>(null);
  let deleting = $state(false);

  async function load() {
    loading = true;
    try {
      const [categoryRows, recipientRows] = await Promise.all([
        listDictionary("category"),
        listDictionary("recipient"),
      ]);
      categories = categoryRows;
      recipients = recipientRows;
    } catch (err) {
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

  function rowsFor(kind: DictKind): DictionaryRow[] {
    return kind === "category" ? categories : recipients;
  }

  const activeRows = $derived(rowsFor(activeKind));
  const preview = $derived(activeRows.slice(0, 5));

  function requestDelete(kind: DictKind, row: DictionaryRow) {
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
        <button
          type="button"
          class:active={activeKind === "category"}
          aria-pressed={activeKind === "category"}
          onclick={() => (activeKind = "category")}
        >
          {t("dictCategories")}
        </button>
        <button
          type="button"
          class:active={activeKind === "recipient"}
          aria-pressed={activeKind === "recipient"}
          onclick={() => (activeKind = "recipient")}
        >
          {t("dictRecipients")}
        </button>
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
    title={activeKind === "category" ? t("dictCategories") : t("dictRecipients")}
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
