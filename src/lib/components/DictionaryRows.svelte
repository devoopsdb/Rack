<script lang="ts">
  import { renameDictionaryEntry } from "../api/dictionaries";
  import type { DictKind, DictionaryRow } from "../api/types";
  import { t, type MessageKey } from "../i18n/index.svelte";
  import Icon from "./Icon.svelte";

  interface Props {
    kind: DictKind;
    rows: DictionaryRow[];
    onrefresh: (toastKey?: MessageKey) => void | Promise<void>;
    ondelete: (row: DictionaryRow) => void;
  }

  let { kind, rows, onrefresh, ondelete }: Props = $props();

  let editingId = $state<number | null>(null);
  let editText = $state("");
  let rowError = $state<{ id: number; message: string } | null>(null);
  let savingId = $state<number | null>(null);

  const readOnly = $derived(kind === "item");
  const showPosition = $derived(kind === "recipient");
  const showPhone = $derived(kind === "recipient" || kind === "supplier");

  function startRename(row: DictionaryRow) {
    if (readOnly) {
      return;
    }
    editingId = row.id;
    editText = row.name;
    rowError = null;
  }

  function cancelRename() {
    editingId = null;
    editText = "";
    rowError = null;
  }

  async function saveRename(row: DictionaryRow) {
    if (savingId === row.id || readOnly) {
      return;
    }
    rowError = null;
    savingId = row.id;
    try {
      await renameDictionaryEntry(kind, row.id, editText);
      editingId = null;
      await onrefresh("dictRenamedToast");
    } catch (err) {
      rowError = {
        id: row.id,
        message: err instanceof Error ? err.message : String(err),
      };
    } finally {
      savingId = null;
    }
  }
</script>

<div class="dictionary-table-wrap">
  <table class="data-table dictionary-table">
    <thead>
      <tr>
        <th scope="col">{t("dictColName")}</th>
        {#if kind === "item"}
          <th scope="col">{t("dictColCategory")}</th>
        {/if}
        {#if showPosition}
          <th scope="col">{t("dictColPosition")}</th>
        {/if}
        {#if showPhone}
          <th scope="col">{t("dictColPhone")}</th>
        {/if}
        <th scope="col" class="numeric">{t("dictColUsage")}</th>
        {#if !readOnly}
          <th scope="col" class="actions-col">{t("commonActions")}</th>
        {/if}
      </tr>
    </thead>
    <tbody>
      {#each rows as row (row.id)}
        <tr>
          <td>
            {#if editingId === row.id}
              <div class="inline-edit">
                <input
                  class="input inline-input"
                  type="text"
                  aria-label={t("dictColName")}
                  bind:value={editText}
                  onkeydown={(event) => {
                    if (event.key === "Enter") {
                      event.preventDefault();
                      void saveRename(row);
                    } else if (event.key === "Escape") {
                      event.stopPropagation();
                      cancelRename();
                    }
                  }}
                />
                <button
                  type="button"
                  class="btn btn-primary btn-small"
                  disabled={savingId === row.id}
                  onclick={() => void saveRename(row)}
                >
                  {t("commonSave")}
                </button>
                <button
                  type="button"
                  class="btn btn-secondary btn-small"
                  disabled={savingId === row.id}
                  onclick={cancelRename}
                >
                  {t("commonCancel")}
                </button>
              </div>
              {#if rowError && rowError.id === row.id}
                <p class="field-error" role="alert">{rowError.message}</p>
              {/if}
            {:else}
              {row.name}
            {/if}
          </td>
          {#if kind === "item"}
            <td>{row.category_name ?? "—"}</td>
          {/if}
          {#if showPosition}
            <td>{row.position ?? "—"}</td>
          {/if}
          {#if showPhone}
            <td>{row.contact_phone ?? "—"}</td>
          {/if}
          <td class="numeric muted">{row.usage_count}</td>
          {#if !readOnly}
            <td class="actions-col">
              <div class="row-actions">
                <button
                  type="button"
                  class="icon-btn"
                  aria-label={`${t("dictRenameLabel")} ${row.name}`}
                  title={t("commonRename")}
                  onclick={() => startRename(row)}
                >
                  <Icon name="edit" size={16} />
                </button>
                <button
                  type="button"
                  class="icon-btn danger"
                  aria-label={`${t("dictDeleteLabel")} ${row.name}`}
                  title={t("commonDelete")}
                  onclick={() => ondelete(row)}
                >
                  <Icon name="trash" size={16} />
                </button>
              </div>
            </td>
          {/if}
        </tr>
      {/each}
    </tbody>
  </table>
</div>
