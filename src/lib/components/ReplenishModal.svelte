<script lang="ts">
  import { untrack } from "svelte";
  import { searchSuppliers } from "../api/dictionaries";
  import { replenishItem } from "../api/operations";
  import type { StockItem, SupplierSuggestion } from "../api/types";
  import { createAutoFillTracker } from "../autoFill";
  import type { AutocompleteOption } from "../autocomplete";
  import { toLocalIso } from "../dates";
  import { t } from "../i18n/index.svelte";
  import { normalizePhone } from "../phone";
  import { foldKey } from "../sort";
  import AutocompleteInput from "./AutocompleteInput.svelte";
  import ConfirmModal from "./ConfirmModal.svelte";
  import DateTimeField from "./DateTimeField.svelte";
  import ItemThumb from "./ItemThumb.svelte";
  import Modal from "./Modal.svelte";
  import PhoneInput from "./PhoneInput.svelte";
  import QuantityStepper from "./QuantityStepper.svelte";

  interface Props {
    item: StockItem;
    onclose: () => void;
    onsuccess: () => void;
  }

  let { item, onclose, onsuccess }: Props = $props();

  let quantity = $state(1);
  const initialOccurredAt = untrack(() => `${toLocalIso(new Date()).slice(0, 16)}:00`);
  let occurredAt = $state(initialOccurredAt);
  let dateTimeError = $state("");
  let note = $state("");
  let noteError = $state("");
  const initialSupplierName = untrack(() => item.last_supplier_name ?? "");
  const initialSupplierPhone = untrack(() => item.last_supplier_phone ?? "");
  let supplierName = $state(initialSupplierName);
  let supplierPhone = $state(initialSupplierPhone);
  let supplierError = $state("");
  let supplierPending = $state(false);
  const autoFill = createAutoFillTracker({
    supplierName: initialSupplierName,
    supplierPhone: initialSupplierPhone,
  });
  let matchedSupplierKey = initialSupplierName ? foldKey(initialSupplierName) : "";
  let submitError = $state("");
  let saving = $state(false);
  let showDiscard = $state(false);

  const savingBlocked = $derived(saving || supplierPending);
  const newBalance = $derived(item.current_balance + quantity);
  const dirty = $derived(
    quantity !== 1 ||
      occurredAt !== initialOccurredAt ||
      note !== "" ||
      supplierName !== initialSupplierName ||
      supplierPhone !== initialSupplierPhone ||
      Boolean(dateTimeError),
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

  function applySupplierAutoFill(found: SupplierSuggestion) {
    supplierName = found.name;
    matchedSupplierKey = foldKey(found.name);
    autoFill.record("supplierName", supplierName, "match");
    if (autoFill.canFill("supplierPhone", supplierPhone)) {
      supplierPhone = found.contact_phone ?? "";
      autoFill.record("supplierPhone", supplierPhone, "match");
    }
  }

  function clearSupplierAutoFill() {
    if (foldKey(supplierName) === matchedSupplierKey) {
      return;
    }
    matchedSupplierKey = foldKey(supplierName);
    if (autoFill.canFill("supplierName", supplierName)) {
      supplierName = "";
      autoFill.record("supplierName", "", "match");
    }
    if (autoFill.canFill("supplierPhone", supplierPhone)) {
      supplierPhone = "";
      autoFill.record("supplierPhone", "", "match");
    }
  }

  function selectSupplierOption(option: AutocompleteOption) {
    if (!option.meta) {
      return;
    }
    const found = option.meta as SupplierSuggestion;
    supplierName = found.name;
    supplierPhone = found.contact_phone ?? "";
    matchedSupplierKey = foldKey(found.name);
    autoFill.record("supplierName", supplierName, "match");
    autoFill.record("supplierPhone", supplierPhone, "match");
  }

  async function submit() {
    noteError = "";
    supplierError = "";
    submitError = "";
    const quantityInvalid =
      !Number.isInteger(quantity) || quantity < 1 || quantity > 999999;
    if (note.trim().length > 500) {
      noteError = t("fieldNoteTooLong");
    }
    const displaySupplier = supplierName.trim().split(/\s+/).join(" ");
    let normalizedSupplierPhone: string | null = "";
    if (!displaySupplier && supplierPhone.trim()) {
      supplierError = t("itemModalSupplierPhoneRequiresSupplier");
    } else if (supplierPhone.trim()) {
      normalizedSupplierPhone = normalizePhone(supplierPhone);
      if (normalizedSupplierPhone === null) {
        supplierError = t("itemModalSupplierPhoneInvalid");
      }
    }
    if (quantityInvalid || noteError || dateTimeError || supplierError) {
      return;
    }
    saving = true;
    try {
      await replenishItem({
        item_id: item.id,
        quantity,
        occurred_at: occurredAt,
        note: note.trim() ? note.trim() : null,
        supplier_name: displaySupplier || null,
        supplier_phone: displaySupplier
          ? normalizedSupplierPhone === ""
            ? ""
            : normalizedSupplierPhone
          : null,
      });
      onsuccess();
    } catch (err) {
      submitError = err instanceof Error ? err.message : String(err);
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
      {saving ? t("replenishModalBusy") : t("commonReplenish")}
    </button>
  </footer>
{/snippet}

<Modal
  title={t("replenishModalTitle")}
  width={640}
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
    <div class="item-summary">
      <ItemThumb imageFile={item.image_file} size={48} name={item.name} />
      <div>
        <strong>{item.name}</strong>
        <p class="muted">
          {item.category_name} · {t("itemModalCurrentStock")}: {item.current_balance}{" "}
          {t("commonPcs")}
        </p>
      </div>
    </div>

    <div class="form-grid">
      <div class="field">
        <label for="replenish-supplier">
          {t("itemModalSupplier")}
          <span class="optional-label">{t("commonOptional")}</span>
        </label>
        <AutocompleteInput
          id="replenish-supplier"
          bind:value={supplierName}
          ariaLabel={t("itemModalSupplier")}
          loadingText={t("commonLoading")}
          emptyText={t("commonNoMatches")}
          fetchOptions={async (query) =>
            (await searchSuppliers(query)).map((found) => ({
              value: found.name,
              hint: found.contact_phone ?? "",
              meta: found,
            }))
          }
          onSelect={selectSupplierOption}
          onExactMatchChange={(option) => {
            if (option?.meta) {
              applySupplierAutoFill(option.meta as SupplierSuggestion);
            } else {
              clearSupplierAutoFill();
            }
          }}
          onPendingChange={(pending) => {
            supplierPending = pending;
          }}
        />
      </div>
      <PhoneInput
        id="replenish-supplier-phone"
        label={t("itemModalSupplierPhone")}
        optionalLabel={t("commonOptional")}
        bind:value={supplierPhone}
        invalid={Boolean(supplierError)}
        error={supplierError}
        ariaLabel={t("itemModalSupplierPhone")}
      />
    </div>

    <div class="field">
      <span class="field-label">{t("fieldQuantity")}</span>
      <QuantityStepper
        bind:value={quantity}
        min={1}
        max={999999}
        label={t("fieldQuantity")}
        invalidMessage={t("replenishModalQtyInvalid")}
      />
    </div>
    <div class="summary-preview" aria-live="polite">
      <span>{t("itemModalCurrentStock")}: <strong>{item.current_balance}</strong></span>
      <span>+</span>
      <strong>{quantity}</strong>
      <span>=</span>
      <strong>{newBalance}</strong>
      <span>{t("commonPcs")}</span>
    </div>

    <DateTimeField bind:value={occurredAt} bind:error={dateTimeError} />

    <div class="field">
      <label for="replenish-note">{t("fieldNote")}</label>
      <textarea
        id="replenish-note"
        class="input textarea"
        maxlength="500"
        bind:value={note}
      ></textarea>
      {#if noteError}
        <p class="field-error" role="alert">{noteError}</p>
      {/if}
    </div>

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
