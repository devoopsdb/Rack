<script lang="ts">
  import { replenishItem } from "../api/operations";
  import type { StockItem } from "../api/types";
  import { toLocalIso } from "../dates";
  import { t } from "../i18n/index.svelte";
  import DateTimeField from "./DateTimeField.svelte";
  import ItemThumb from "./ItemThumb.svelte";
  import Modal from "./Modal.svelte";
  import QuantityStepper from "./QuantityStepper.svelte";

  interface Props {
    item: StockItem;
    onclose: () => void;
    onsuccess: () => void;
  }

  let { item, onclose, onsuccess }: Props = $props();

  let quantity = $state(1);
  let occurredAt = $state(toLocalIso(new Date()));
  let dateTimeError = $state("");
  let note = $state("");
  let noteError = $state("");
  let submitError = $state("");
  let saving = $state(false);

  async function submit() {
    noteError = "";
    submitError = "";
    const quantityInvalid =
      !Number.isInteger(quantity) || quantity < 1 || quantity > 999999;
    if (note.trim().length > 500) {
      noteError = t("fieldNoteTooLong");
    }
    if (quantityInvalid || noteError || dateTimeError) {
      return;
    }
    saving = true;
    try {
      await replenishItem({
        item_id: item.id,
        quantity,
        occurred_at: occurredAt,
        note: note.trim() ? note.trim() : null,
      });
      onsuccess();
    } catch (err) {
      submitError = err instanceof Error ? err.message : String(err);
    } finally {
      saving = false;
    }
  }
</script>

<Modal
  title={t("replenishModalTitle")}
  width={640}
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
    <div class="item-summary">
      <ItemThumb imageFile={item.image_file} size={48} name={item.name} />
      <div>
        <strong>{item.name}</strong>
        <p class="muted">
          {t("itemModalCurrentStock")}: {item.current_balance} {t("commonPcs")}
        </p>
      </div>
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

    <DateTimeField bind:value={occurredAt} bind:error={dateTimeError} />

    <div class="field">
      <label for="replenish-note">{t("fieldNote")}</label>
      <textarea
        id="replenish-note"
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
        {saving ? t("replenishModalBusy") : t("commonReplenish")}
      </button>
    </footer>
  </form>
</Modal>
