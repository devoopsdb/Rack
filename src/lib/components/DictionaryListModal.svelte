<script lang="ts">
  import type { DictKind, DictionaryRow } from "../api/types";
  import { foldKey } from "../sort";
  import { t, type MessageKey } from "../i18n/index.svelte";
  import DictionaryRows from "./DictionaryRows.svelte";
  import Icon from "./Icon.svelte";
  import Modal from "./Modal.svelte";

  interface Props {
    kind: DictKind;
    title: string;
    rows: DictionaryRow[];
    onclose: () => void;
    onrefresh: (toastKey?: MessageKey) => void | Promise<void>;
    ondelete: (row: DictionaryRow) => void;
  }

  let { kind, title, rows, onclose, onrefresh, ondelete }: Props = $props();
  let search = $state("");
  const filtered = $derived.by(() => {
    const key = foldKey(search);
    if (!key) {
      return rows;
    }
    return rows.filter((row) => foldKey(row.name).includes(key));
  });
</script>

<Modal title={t("dictListTitle", { name: title, count: rows.length })} width={760} {onclose}>
  <div class="field">
    <label for="dictionary-search">{t("dictSearchPlaceholder")}</label>
    <div class="search-input-wrap">
      <Icon name="search" size={16} />
      <input
        id="dictionary-search"
        class="input"
        type="text"
        placeholder={t("dictSearchPlaceholder")}
        bind:value={search}
      />
    </div>
  </div>
  {#if filtered.length === 0}
    <p class="empty-note">{t("dictNoMatches")}</p>
  {:else}
    <DictionaryRows {kind} rows={filtered} {onrefresh} {ondelete} />
  {/if}
</Modal>
