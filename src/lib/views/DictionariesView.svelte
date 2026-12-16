<script lang="ts">
  import { deleteDictionaryEntry, listDictionary } from "../api/dictionaries";
  import type { DictKind, DictionaryRow } from "../api/types";
  import ConfirmModal from "../components/ConfirmModal.svelte";
  import DictionaryCard from "../components/DictionaryCard.svelte";
  import DictionaryListModal from "../components/DictionaryListModal.svelte";
  import { t, type MessageKey } from "../i18n/index.svelte";

  interface Props {
    active?: boolean;
    onnotify?: (message: string, kind?: "success" | "error") => void;
  }

  let { active = true, onnotify = () => {} }: Props = $props();

  let categories = $state<DictionaryRow[]>([]);
  let recipients = $state<DictionaryRow[]>([]);
  let loading = $state(true);
  let showAllKind = $state<DictKind | null>(null);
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

  <div class="dictionary-grid">
    <DictionaryCard
      kind="category"
      title={t("dictCategories")}
      hint={t("dictHintCategories")}
      rows={categories}
      {loading}
      onshowall={() => (showAllKind = "category")}
      onrefresh={refresh}
      ondelete={(row) => requestDelete("category", row)}
    />
    <DictionaryCard
      kind="recipient"
      title={t("dictRecipients")}
      hint={t("dictHintRecipients")}
      rows={recipients}
      {loading}
      onshowall={() => (showAllKind = "recipient")}
      onrefresh={refresh}
      ondelete={(row) => requestDelete("recipient", row)}
    />
  </div>
</div>

{#if showAllKind}
  <DictionaryListModal
    kind={showAllKind}
    title={showAllKind === "category" ? t("dictCategories") : t("dictRecipients")}
    rows={rowsFor(showAllKind)}
    onclose={() => (showAllKind = null)}
    onrefresh={refresh}
    ondelete={(row) => requestDelete(showAllKind as DictKind, row)}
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
