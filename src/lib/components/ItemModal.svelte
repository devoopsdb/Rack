<script lang="ts">
  import { untrack } from "svelte";
  import { open } from "@tauri-apps/plugin-dialog";
  import { searchDictionary, searchItems, searchSuppliers } from "../api/dictionaries";
  import { createItem, previewImage, updateItem } from "../api/stock";
  import type {
    ItemSuggestion,
    StockItem,
    SupplierSuggestion,
  } from "../api/types";
  import type { AutocompleteOption } from "../autocomplete";
  import { createAutoFillTracker } from "../autoFill";
  import { t } from "../i18n/index.svelte";
  import { normalizePhone } from "../phone";
  import { foldKey } from "../sort";
  import AutocompleteInput from "./AutocompleteInput.svelte";
  import ConfirmModal from "./ConfirmModal.svelte";
  import Icon from "./Icon.svelte";
  import Modal from "./Modal.svelte";
  import PhoneInput from "./PhoneInput.svelte";
  import QuantityStepper from "./QuantityStepper.svelte";

  type SavedToastKey =
    | "itemModalAddedToast"
    | "itemModalSavedToast"
    | "itemModalQuantityAddedToast";

  interface Props {
    item?: StockItem | null;
    onclose: () => void;
    onsaved: (messageKey: SavedToastKey) => void;
  }

  let { item = null, onclose, onsaved }: Props = $props();
  const isEdit = $derived(Boolean(item));

  const initialCategory = untrack(() => item?.category_name ?? "");
  const initialName = untrack(() => item?.name ?? "");
  const initialQuantity = untrack(() => item?.current_balance ?? 1);
  let name = $state(initialName);
  let category = $state(initialCategory);
  let supplierName = $state("");
  let supplierPhone = $state("");
  let quantity = $state(initialQuantity);
  let existingItem = $state<ItemSuggestion | null>(null);
  let namePending = $state(false);
  let supplierPending = $state(false);
  const autoFill = createAutoFillTracker(
    untrack(() => item)
      ? {}
      : { category: initialCategory, supplierName: "", supplierPhone: "" },
  );
  let matchedItemKey = "";
  let matchedSupplierKey = "";
  let imageSourcePath = $state<string | null>(null);
  let removeImage = $state(false);
  let imagePreview = $state<string | null>(null);
  let imageError = $state("");
  let errName = $state("");
  let errCategory = $state("");
  let errSupplier = $state("");
  let submitError = $state("");
  let saving = $state(false);
  let showDiscard = $state(false);

  const dirty = $derived(
    name !== initialName ||
      category !== initialCategory ||
      supplierName !== "" ||
      supplierPhone !== "" ||
      quantity !== initialQuantity ||
      imageSourcePath !== null ||
      removeImage,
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

  const savingBlocked = $derived(saving || namePending || supplierPending);
  const quantityLabel = $derived(
    existingItem ? t("itemModalAddQuantity") : t("itemModalInitialQty"),
  );

  $effect(() => {
    const existing = item?.image_file;
    if (existing && !imageSourcePath && !removeImage && !imagePreview) {
      void previewImage(existing)
        .then((url) => {
          if (!imageSourcePath && !removeImage && !imagePreview) {
            imagePreview = url;
          }
        })
        .catch(() => {
          imagePreview = null;
        });
    }
  });

  function applyItemAutoFill(found: ItemSuggestion) {
    existingItem = found;
    matchedItemKey = foldKey(found.name);
    if (autoFill.canFill("category", category)) {
      category = found.category_name;
      autoFill.record("category", category, "item");
    }
    const nextSupplierName = found.last_supplier_name ?? "";
    if (
      autoFill.ownerOf("supplierName") !== "supplier" &&
      autoFill.canFill("supplierName", supplierName)
    ) {
      supplierName = nextSupplierName;
      matchedSupplierKey = foldKey(supplierName);
      autoFill.record("supplierName", supplierName, "item");
    }
    const nextSupplierPhone = found.last_supplier_phone ?? "";
    if (
      autoFill.ownerOf("supplierPhone") !== "supplier" &&
      autoFill.canFill("supplierPhone", supplierPhone)
    ) {
      supplierPhone = nextSupplierPhone;
      autoFill.record("supplierPhone", supplierPhone, "item");
    }
  }

  function clearItemAutoFill() {
    if (foldKey(name) === matchedItemKey) {
      return;
    }
    matchedItemKey = foldKey(name);
    existingItem = null;
    if (autoFill.ownerOf("category") === "item" && autoFill.canFill("category", category)) {
      category = "";
      autoFill.record("category", "", "item");
    }
    if (
      autoFill.ownerOf("supplierName") === "item" &&
      autoFill.canFill("supplierName", supplierName)
    ) {
      supplierName = "";
      autoFill.record("supplierName", "", "item");
    }
    if (
      autoFill.ownerOf("supplierPhone") === "item" &&
      autoFill.canFill("supplierPhone", supplierPhone)
    ) {
      supplierPhone = "";
      autoFill.record("supplierPhone", "", "item");
    }
  }

  function applySupplierAutoFill(found: SupplierSuggestion) {
    supplierName = found.name;
    matchedSupplierKey = foldKey(found.name);
    autoFill.record("supplierName", supplierName, "supplier");
    if (autoFill.canFill("supplierPhone", supplierPhone)) {
      supplierPhone = found.contact_phone ?? "";
      autoFill.record("supplierPhone", supplierPhone, "supplier");
    }
  }

  function clearSupplierAutoFill() {
    if (foldKey(supplierName) === matchedSupplierKey) {
      return;
    }
    matchedSupplierKey = foldKey(supplierName);
    if (
      autoFill.ownerOf("supplierName") === "supplier" &&
      autoFill.canFill("supplierName", supplierName)
    ) {
      supplierName = "";
      autoFill.record("supplierName", "", "supplier");
    }
    if (
      autoFill.ownerOf("supplierPhone") === "supplier" &&
      autoFill.canFill("supplierPhone", supplierPhone)
    ) {
      supplierPhone = "";
      autoFill.record("supplierPhone", "", "supplier");
    }
  }

  async function chooseImage() {
    imageError = "";
    try {
      const selected = await open({
        multiple: false,
        filters: [{ name: "Image", extensions: ["jpg", "jpeg", "png", "webp"] }],
      });
      if (typeof selected !== "string" || !selected) {
        return;
      }
      const url = await previewImage(selected);
      imageSourcePath = selected;
      imagePreview = url;
      removeImage = false;
    } catch (err) {
      imageError = err instanceof Error ? err.message : t("itemModalImageError");
    }
  }

  function clearImage() {
    if (imageSourcePath) {
      imageSourcePath = null;
      imagePreview = null;
    } else {
      imagePreview = null;
      removeImage = Boolean(item?.image_file);
    }
    imageError = "";
  }

  function selectItemOption(option: AutocompleteOption) {
    if (!option.meta) {
      return;
    }
    const found = option.meta as ItemSuggestion;
    existingItem = found;
    matchedItemKey = foldKey(found.name);
    category = found.category_name;
    supplierName = found.last_supplier_name ?? "";
    supplierPhone = found.last_supplier_phone ?? "";
    matchedSupplierKey = foldKey(supplierName);
    autoFill.record("category", category, "item");
    autoFill.record("supplierName", supplierName, "item");
    autoFill.record("supplierPhone", supplierPhone, "item");
  }

  function selectSupplierOption(option: AutocompleteOption) {
    if (!option.meta) {
      return;
    }
    const found = option.meta as SupplierSuggestion;
    supplierName = found.name;
    supplierPhone = found.contact_phone ?? "";
    matchedSupplierKey = foldKey(found.name);
    autoFill.record("supplierName", supplierName, "supplier");
    autoFill.record("supplierPhone", supplierPhone, "supplier");
  }

  async function save() {
    errName = "";
    errCategory = "";
    errSupplier = "";
    submitError = "";
    const displayName = name.trim().split(/\s+/).join(" ");
    const displayCategory = category.trim().split(/\s+/).join(" ");
    const displaySupplier = supplierName.trim().split(/\s+/).join(" ");
    if (!displayName) {
      errName = t("itemModalNameRequired");
    } else if (displayName.length > 250) {
      errName = t("itemModalNameTooLong");
    }
    if (!displayCategory) {
      errCategory = t("itemModalCategoryRequired");
    } else if (displayCategory.length > 150) {
      errCategory = t("itemModalCategoryTooLong");
    }
    let quantityInvalid = false;
    if (
      !Number.isInteger(quantity) ||
      quantity < 0 ||
      quantity > 999999
    ) {
      quantityInvalid = true;
    }
    let normalizedSupplierPhone: string | null = "";
    if (!isEdit && quantity > 0) {
      if (!displaySupplier && supplierPhone.trim()) {
        errSupplier = t("itemModalSupplierPhoneRequiresSupplier");
      } else if (supplierPhone.trim()) {
        normalizedSupplierPhone = normalizePhone(supplierPhone);
        if (normalizedSupplierPhone === null) {
          errSupplier = t("itemModalSupplierPhoneInvalid");
        }
      }
    }
    if (errName || errCategory || errSupplier || quantityInvalid) {
      return;
    }
    saving = true;
    try {
      if (item) {
        await updateItem(item.id, {
          name: displayName,
          category_name: displayCategory,
          current_balance: quantity,
          image_source_path: imageSourcePath,
          remove_image: removeImage,
        });
        onsaved("itemModalSavedToast");
      } else {
        const useSupplier = quantity > 0 && displaySupplier.length > 0;
        await createItem({
          name: displayName,
          category_name: displayCategory,
          initial_quantity: quantity,
          image_source_path: imageSourcePath,
          supplier_name: useSupplier ? displaySupplier : null,
          supplier_phone: useSupplier
            ? normalizedSupplierPhone === ""
              ? ""
              : normalizedSupplierPhone
            : null,
        });
        if (existingItem) {
          onsaved(quantity > 0 ? "itemModalQuantityAddedToast" : "itemModalSavedToast");
        } else {
          onsaved("itemModalAddedToast");
        }
      }
    } catch (err) {
      submitError = err instanceof Error ? err.message : String(err);
    } finally {
      saving = false;
    }
  }
</script>

{#snippet modalFooter()}
  <footer class="modal-footer">
    <button
      type="button"
      class="btn btn-secondary"
      disabled={saving}
      onclick={() => requestClose()}
    >
      {t("commonCancel")}
    </button>
    <button
      type="button"
      class="btn btn-primary"
      disabled={savingBlocked}
      onclick={() => void save()}
    >
      {saving ? t("commonSaving") : t("commonSave")}
    </button>
  </footer>
{/snippet}

<Modal
  title={isEdit ? t("itemModalEditTitle") : t("itemModalAddTitle")}
  width={640}
  onclose={requestClose}
  closeDisabled={saving}
  footer={modalFooter}
>
  <form
    class="form-grid"
    onsubmit={(event) => {
      event.preventDefault();
      void save();
    }}
  >
    <div class="field span-2">
      <label for="item-name">{t("itemModalName")}</label>
      {#if isEdit}
        <input
          id="item-name"
          class="input"
          bind:value={name}
          aria-label={t("itemModalName")}
          aria-invalid={Boolean(errName)}
        />
      {:else}
        <AutocompleteInput
          id="item-name"
          bind:value={name}
          ariaLabel={t("itemModalName")}
          invalid={Boolean(errName)}
          loadingText={t("commonLoading")}
          emptyText={t("commonNoMatches")}
          fetchOptions={async (query) =>
            (await searchItems(query)).map((found) => ({
              value: found.name,
              hint: found.category_name,
              meta: found,
            }))
          }
          onSelect={selectItemOption}
          onExactMatchChange={(option) => {
            if (option?.meta) {
              applyItemAutoFill(option.meta as ItemSuggestion);
            } else {
              clearItemAutoFill();
            }
          }}
          onPendingChange={(pending) => {
            namePending = pending;
          }}
        />
      {/if}
      {#if errName}
        <p class="field-error" role="alert">{errName}</p>
      {/if}
    </div>

    <div class="field span-2">
      <label for="item-category">{t("itemModalCategory")}</label>
      <AutocompleteInput
        id="item-category"
        bind:value={category}
        ariaLabel={t("itemModalCategory")}
        invalid={Boolean(errCategory)}
        loadingText={t("commonLoading")}
        emptyText={t("commonNoMatches")}
        fetchSuggestions={(query) => searchDictionary("category", query)}
      />
      {#if errCategory}
        <p class="field-error" role="alert">{errCategory}</p>
      {/if}
    </div>

    {#if !isEdit}
      <div class="field">
        <label for="item-supplier">
          {t("itemModalSupplier")}
          <span class="optional-label">{t("commonOptional")}</span>
        </label>
        <AutocompleteInput
          id="item-supplier"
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
        id="item-supplier-phone"
        label={t("itemModalSupplierPhone")}
        optionalLabel={t("commonOptional")}
        bind:value={supplierPhone}
        invalid={Boolean(errSupplier)}
        error={errSupplier}
        ariaLabel={t("itemModalSupplierPhone")}
      />
    {/if}

    <div class="field">
      <span class="field-label">
        {isEdit ? t("itemModalCurrentStock") : quantityLabel}
      </span>
      <QuantityStepper
        bind:value={quantity}
        min={0}
        max={999999}
        label={isEdit ? t("itemModalCurrentStock") : quantityLabel}
        invalidMessage={t("itemModalQuantityInvalid")}
      />
    </div>

    <div class="field">
      <span class="field-label">{t("itemModalImage")}</span>
      <div class="image-picker">
        <div class="image-preview">
          {#if imagePreview}
            <img src={imagePreview} alt={t("itemModalImageAlt")} />
          {:else}
            <div class="image-placeholder" role="img" aria-label={t("itemModalPlaceholderAlt")}>
              <Icon name="image" size={24} />
            </div>
          {/if}
        </div>
        <div class="image-actions">
          <button type="button" class="btn btn-secondary btn-small" onclick={() => void chooseImage()}>
            {imagePreview ? t("itemModalReplaceImage") : t("itemModalChooseImage")}
          </button>
          {#if imagePreview}
            <button type="button" class="btn btn-quiet btn-small" onclick={clearImage}>
              {t("itemModalRemoveImage")}
            </button>
          {/if}
        </div>
      </div>
      {#if imageError}
        <p class="field-error" role="alert">{imageError}</p>
      {/if}
    </div>

    {#if !isEdit && existingItem}
      <div class="summary-preview span-2" aria-live="polite">
        <span>{t("itemModalExistingStock", { count: existingItem.current_balance })}</span>
        <span>+</span>
        <strong>{quantity}</strong>
        <span>=</span>
        <strong>{existingItem.current_balance + quantity}</strong>
        <span>{t("commonPcs")}</span>
      </div>
    {/if}

    {#if submitError}
      <p class="form-error span-2" role="alert">{submitError}</p>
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
