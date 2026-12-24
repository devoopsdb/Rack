<script lang="ts">
  import { searchPositions, searchRecipients } from "../api/dictionaries";
  import { issueItems } from "../api/operations";
  import type { RecipientSuggestion, StockItem } from "../api/types";
  import { createAutoFillTracker } from "../autoFill";
  import type { AutocompleteOption } from "../autocomplete";
  import { colorForName } from "../chart";
  import { toLocalIso } from "../dates";
  import { t } from "../i18n/index.svelte";
  import { normalizePhone } from "../phone";
  import { foldKey } from "../sort";
  import AutocompleteInput from "./AutocompleteInput.svelte";
  import ConfirmModal from "./ConfirmModal.svelte";
  import DateTimeField from "./DateTimeField.svelte";
  import Icon from "./Icon.svelte";
  import ItemThumb from "./ItemThumb.svelte";
  import Modal from "./Modal.svelte";
  import PhoneInput from "./PhoneInput.svelte";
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
  let recipientPosition = $state("");
  let recipientPhone = $state("");
  const initialOccurredAt = `${toLocalIso(new Date()).slice(0, 16)}:00`;
  let occurredAt = $state(initialOccurredAt);
  let dateTimeError = $state("");
  let note = $state("");
  let recipientError = $state("");
  let positionError = $state("");
  let phoneError = $state("");
  let linesError = $state("");
  let noteError = $state("");
  let submitError = $state("");
  let saving = $state(false);
  let recipientPending = $state(false);
  let positionPending = $state(false);
  let showDiscard = $state(false);
  const autoFill = createAutoFillTracker({ position: "", phone: "" });
  let matchedRecipientKey = "";
  let initialized = false;

  const savingBlocked = $derived(saving || recipientPending || positionPending);

  $effect(() => {
    if (!initialized && items.length > 0) {
      initialized = true;
      lines = items.map((item) => ({ item_id: item.id, quantity: 1 }));
    }
  });

  const itemsById = $derived(new Map(items.map((item) => [item.id, item])));
  const bulk = $derived(items.length > 1);
  const dirty = $derived(
    initialized &&
      (recipientName !== "" ||
        recipientPosition !== "" ||
        recipientPhone !== "" ||
        note !== "" ||
        occurredAt !== initialOccurredAt ||
        Boolean(dateTimeError) ||
        lines.length !== items.length ||
        lines.some((line) => line.quantity !== 1 || !itemsById.has(line.item_id))),
  );

  function requestClose() {
    if (saving) {
      return;
    }
    if (dirty) {
      showDiscard = true;
      return;
    }
    onclose();
  }

  function discardAndClose() {
    showDiscard = false;
    onclose();
  }

  function availableFor(itemId: number): number {
    return itemsById.get(itemId)?.current_balance ?? 0;
  }

  function removeLine(itemId: number) {
    lines = lines.filter((line) => line.item_id !== itemId);
    linesError = lines.length === 0 ? t("issueModalNoItems") : "";
  }

  function applyRecipientAutoFill(found: RecipientSuggestion) {
    recipientName = found.name;
    matchedRecipientKey = foldKey(found.name);
    if (autoFill.canFill("position", recipientPosition)) {
      recipientPosition = found.position ?? "";
      autoFill.record("position", recipientPosition, "match");
    }
    if (autoFill.canFill("phone", recipientPhone)) {
      recipientPhone = found.contact_phone ?? "";
      autoFill.record("phone", recipientPhone, "match");
    }
  }

  function clearRecipientAutoFill() {
    if (foldKey(recipientName) === matchedRecipientKey) {
      return;
    }
    matchedRecipientKey = foldKey(recipientName);
    if (autoFill.canFill("position", recipientPosition)) {
      recipientPosition = "";
      autoFill.record("position", "", "match");
    }
    if (autoFill.canFill("phone", recipientPhone)) {
      recipientPhone = "";
      autoFill.record("phone", "", "match");
    }
  }

  function selectRecipientOption(option: AutocompleteOption) {
    if (!option.meta) {
      return;
    }
    const found = option.meta as RecipientSuggestion;
    recipientName = found.name;
    matchedRecipientKey = foldKey(found.name);
    recipientPosition = found.position ?? "";
    recipientPhone = found.contact_phone ?? "";
    autoFill.record("position", recipientPosition, "match");
    autoFill.record("phone", recipientPhone, "match");
  }

  async function submit() {
    recipientError = "";
    positionError = "";
    phoneError = "";
    linesError = "";
    noteError = "";
    submitError = "";
    const displayRecipient = recipientName.trim().split(/\s+/).join(" ");
    if (!displayRecipient) {
      recipientError = t("issueModalRecipientRequired");
    } else if (displayRecipient.length > 200) {
      recipientError = t("issueModalRecipientTooLong");
    }
    const displayPosition = recipientPosition.trim().split(/\s+/).join(" ");
    if (displayPosition.length > 150) {
      positionError = t("issueModalPositionTooLong");
    }
    let normalizedPhone: string | null = "";
    if (recipientPhone.trim()) {
      normalizedPhone = normalizePhone(recipientPhone);
      if (normalizedPhone === null) {
        phoneError = t("issueModalRecipientPhoneInvalid");
      }
    }
    if (lines.length === 0) {
      linesError = t("issueModalNoItems");
    }
    let quantityInvalid = false;
    for (const line of lines) {
      const available = availableFor(line.item_id);
      if (!Number.isInteger(line.quantity) || line.quantity < 1) {
        quantityInvalid = true;
        break;
      }
      if (line.quantity > available) {
        linesError = t("issueModalQtyExceedsAvailable", { count: available });
        quantityInvalid = true;
        break;
      }
    }
    if (note.trim().length > 500) {
      noteError = t("fieldNoteTooLong");
    }
    if (
      recipientError ||
      positionError ||
      phoneError ||
      linesError ||
      quantityInvalid ||
      noteError ||
      dateTimeError
    ) {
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
        recipient_position: displayPosition,
        recipient_phone: normalizedPhone,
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

{#snippet modalFooter()}
  <footer class="modal-footer">
    <button type="button" class="btn btn-secondary" disabled={saving} onclick={() => requestClose()}>
      {t("commonCancel")}
    </button>
    <button
      type="button"
      class="btn btn-primary"
      disabled={savingBlocked}
      onclick={() => void submit()}
    >
      {saving ? t("issueModalBusy") : t("commonIssue")}
    </button>
  </footer>
{/snippet}

<Modal
  title={t("issueModalTitle")}
  width={760}
  initialFocus="#issue-recipient"
  onclose={requestClose}
  closeDisabled={saving}
  footer={modalFooter}
>
  <form
    class="form-stack"
    onsubmit={(event) => {
      event.preventDefault();
      void submit();
    }}
  >
    <section class="form-section">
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
    </section>

    <section class="form-section">
      <div class="field">
        <label for="issue-recipient">{t("issueModalRecipient")}</label>
        <AutocompleteInput
          id="issue-recipient"
          bind:value={recipientName}
          ariaLabel={t("issueModalRecipient")}
          invalid={Boolean(recipientError)}
          placeholder={t("issueModalRecipientPlaceholder")}
          loadingText={t("commonLoading")}
          emptyText={t("commonNoMatches")}
          fetchOptions={async (query) =>
            (await searchRecipients(query)).map((found) => ({
              value: found.name,
              hint: found.position ?? "",
              meta: found,
            }))
          }
          onSelect={selectRecipientOption}
          onExactMatchChange={(option) => {
            if (option?.meta) {
              applyRecipientAutoFill(option.meta as RecipientSuggestion);
            } else {
              clearRecipientAutoFill();
            }
          }}
          onPendingChange={(pending) => {
            recipientPending = pending;
          }}
        />
        {#if recipientError}
          <p class="field-error" role="alert">{recipientError}</p>
        {/if}
      </div>

      <div class="form-grid">
        <div class="field">
          <label for="issue-recipient-position">
            {t("issueModalRecipientPosition")}
            <span class="optional-label">{t("commonOptional")}</span>
          </label>
          <AutocompleteInput
            id="issue-recipient-position"
            bind:value={recipientPosition}
            ariaLabel={t("issueModalRecipientPosition")}
            invalid={Boolean(positionError)}
            loadingText={t("commonLoading")}
            emptyText={t("commonNoMatches")}
            fetchSuggestions={(query) => searchPositions(query)}
            onPendingChange={(pending) => {
              positionPending = pending;
            }}
          />
          {#if positionError}
            <p class="field-error" role="alert">{positionError}</p>
          {/if}
        </div>
        <PhoneInput
          id="issue-recipient-phone"
          label={t("issueModalRecipientPhone")}
          optionalLabel={t("commonOptional")}
          bind:value={recipientPhone}
          invalid={Boolean(phoneError)}
          error={phoneError}
          ariaLabel={t("issueModalRecipientPhone")}
        />
      </div>
    </section>

    <section class="form-section">
      <DateTimeField bind:value={occurredAt} bind:error={dateTimeError} />

      <div class="field">
        <label for="issue-note">{t("fieldNote")}</label>
        <textarea
          id="issue-note"
          class="input textarea"
          maxlength="500"
          bind:value={note}
        ></textarea>
        {#if noteError}
          <p class="field-error" role="alert">{noteError}</p>
        {/if}
      </div>
    </section>

    {#if submitError}
      <p class="form-error" role="alert">{submitError}</p>
    {/if}
  </form>
</Modal>

{#if showDiscard}
  <ConfirmModal
    title={t("discardChangesTitle")}
    message={t("discardChangesMessage")}
    confirmLabel={t("discardChangesConfirm")}
    onconfirm={discardAndClose}
    oncancel={() => (showDiscard = false)}
  />
{/if}
