<script lang="ts">
  import type { DictKind, DictionaryRow } from "../api/types";
  import { t, type MessageKey } from "../i18n/index.svelte";
  import DictionaryRows from "./DictionaryRows.svelte";

  interface Props {
    kind: DictKind;
    title: string;
    hint: string;
    rows: DictionaryRow[];
    loading: boolean;
    onshowall: () => void;
    onrefresh: (toastKey?: MessageKey) => void | Promise<void>;
    ondelete: (row: DictionaryRow) => void;
  }

  let { kind, title, hint, rows, loading, onshowall, onrefresh, ondelete }: Props = $props();
  const preview = $derived(rows.slice(0, 5));
</script>

<section class="card dictionary-card">
  <header class="card-header">
    <div>
      <h2>{title}</h2>
      <p class="card-count">{t("dictTotal", { count: rows.length })}</p>
    </div>
    {#if rows.length > 5}
      <button type="button" class="btn btn-secondary btn-small" onclick={onshowall}>
        {t("commonShowAll")}
      </button>
    {/if}
  </header>
  <p class="card-hint">{hint}</p>
  {#if loading}
    <p class="empty-note" role="status">{t("dictLoading")}</p>
  {:else if rows.length === 0}
    <p class="empty-note">{t("dictEmpty")}</p>
  {:else}
    <DictionaryRows {kind} rows={preview} {onrefresh} {ondelete} />
  {/if}
</section>
