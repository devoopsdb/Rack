<script lang="ts">
  import { searchDictionary } from "../api/dictionaries";
  import { issueItems } from "../api/operations";
  import type { StockItem } from "../api/types";
  import { colorForName } from "../chart";
  import { toLocalIso } from "../dates";
  import { t } from "../i18n/index.svelte";
  import AutocompleteInput from "./AutocompleteInput.svelte";
  import DateTimeField from "./DateTimeField.svelte";
  import Icon from "./Icon.svelte";
  import ItemThumb from "./ItemThumb.svelte";
  import Modal from "./Modal.svelte";
  import QuantityStepper from "./QuantityStepper.svelte";

  interface IssueLine {
    item_id: number;
    quantity: number;
  }

  interface Props {
    items: StockItem[];
    onclose: () => void;
    onsuccess: () => void;
    onrefresh?: () => void;
  }

  let { items, onclose, onsuccess, onrefresh = () => {} }: Props = $props();

  let lines = $state<IssueLine[]>([]);
  let recipientName = $state("");
  let occurredAt = $state(toLocalIso(new Date()));
  let dateTimeError = $state("");
  let note = $state("");
  let recipientError = $state("");
  let linesError = $state("");
  let noteError = $state("");
  let submitError = $state("");
  let saving = $state(false);
  let initialized = false;

  $effect(() => {
    if (!initialized && items.length > 0) {
      initialized = true;
      lines = items.map((item) => ({ item_id: item.id, quantity: 1 }));
    }
  });

  const itemsById = $derived(new Map(items.map((item) => [item.id, item])));
  const bulk = $derived(items.length > 1);

  function availableFor(itemId: number): number {
    return itemsById.get(itemId)?.current_balance ?? 0;
  }

  function removeLine(itemId: number) {
    lines = lines.filter((line) => line.item_id !== itemId);
    linesError = lines.length === 0 ? t("issueModalNoItems") : "";
  }

  async function submit() {
    recipientError = "";
    linesError = "";
    noteError = "";
    submitError = "";
    const displayRecipient = recipientName.trim().split(/\s+/).join(" ");
    if (!displayRecipient) {
      recipientError = t("issueModalRecipientRequired");
    } else if (displayRecipient.length > 200) {
      recipientError = t("issueModalRecipientTooLong");
    }
    if (lines.length === 0) {
      linesError = t("issueModalNoItems");
    }
    let quantityInvalid = false;
    for (const line of lines) {
      const available = availableFor(line.item_id);
      if (
        !Number.isInteger(line.quantity) ||
        line.quantity < 1 ||
        line.quantity > available
      ) {
        quantityInvalid = true;
        break;
      }
    }
    if (note.trim().length > 500) {
      noteError = t("fieldNoteTooLong");
    }
    if (recipientError || linesError || quantityInvalid || noteError || dateTimeError) {
      return;
    }
    saving = true;
    try {
      await issueItems({
        lines: lines.map((line) => ({
          item_id: line.item_id,
          quantity: line.quantity,
        })),
        recipient_name: displayRecipient,
        occurred_at: occurredAt,
        note: note.trim() ? note.trim() : null,
      });
      onsuccess();
    } catch (err) {
      submitError = err instanceof Error ? err.message : String(err);
      onrefresh();
    } finally {
      saving = false;
    }
  }
</script>

<Modal
  title={t("issueModalTitle")}
  subtitle={t("issueModalSubtitle")}
  width={760}
  {onclose}
  closeDisabled={saving}
>
  <form
    class="form-stack"
    onsubmit={(event) => {
      event.preventDefault();
      void submit();
    }}
  >
    <div class="issue-lines">
      {#each lines as line (line.item_id)}
        {@const item = itemsById.get(line.item_id)}
        {@const available = availableFor(line.item_id)}
        {#if item}
          <div class="issue-line">
            <ItemThumb imageFile={item.image_file} size={40} name={item.name} />
            <div class="issue-line-main">
              <strong>{item.name}</strong>
              <div class="issue-line-meta">
                <span class="category-chip" style={`--cat-color:${colorForName(item.category_name)}`}>
                  <span class="chip-dot"></span>
                  {item.category_name}
                </span>
                <span class="muted">{t("issueModalAvailable", { count: available })}</span>
              </div>
            </div>
            <QuantityStepper
              bind:value={line.quantity}
              min={1}
              max={Math.max(1, available)}
              label={`${item.name} ${t("fieldQuantity")}`}
              invalidMessage={t("issueModalQtyInvalid", { max: Math.max(1, available) })}
              disabled={available <= 0}
            />
            {#if bulk}
              <button
                type="button"
                class="icon-btn"
                aria-label={t("issueModalRemoveLine")}
                onclick={() => removeLine(line.item_id)}
              >
                <Icon name="x" size={16} />
              </button>
            {/if}
          </div>
        {/if}
      {/each}
    </div>
    {#if linesError}
      <p class="field-error" role="alert">{linesError}</p>
    {/if}

    <div class="field">
      <label for="issue-recipient">{t("issueModalRecipient")}</label>
      <AutocompleteInput
        id="issue-recipient"
        bind:value={recipientName}
        ariaLabel={t("issueModalRecipient")}
        invalid={Boolean(recipientError)}
        placeholder={t("issueModalRecipientPlaceholder")}
        fetchSuggestions={(query) => searchDictionary("recipient", query)}
      />
      {#if recipientError}
        <p class="field-error" role="alert">{recipientError}</p>
      {/if}
    </div>

    <DateTimeField bind:value={occurredAt} bind:error={dateTimeError} />

    <div class="field">
      <label for="issue-note">{t("fieldNote")}</label>
      <textarea
        id="issue-note"
        class="input textarea"
        maxlength="500"
        placeholder={t("fieldNotePlaceholder")}
        bind:value={note}
      ></textarea>
      {#if noteError}
        <p class="field-error" role="alert">{noteError}</p>
      {/if}
    </div>

    {#if submitError}
      <p class="form-error" role="alert">{submitError}</p>
    {/if}

    <footer class="modal-footer">
      <button type="button" class="btn btn-secondary" disabled={saving} onclick={() => onclose()}>
        {t("commonCancel")}
      </button>
      <button type="submit" class="btn btn-primary" disabled={saving}>
        {saving ? t("issueModalBusy") : t("commonIssue")}
      </button>
    </footer>
  </form>
</Modal>
