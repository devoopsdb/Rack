<script lang="ts">
  import { untrack } from "svelte";
  import { open } from "@tauri-apps/plugin-dialog";
  import { createItem, previewImage, updateItem } from "../api/stock";
  import { searchDictionary } from "../api/dictionaries";
  import type { StockItem } from "../api/types";
  import { t } from "../i18n/index.svelte";
  import AutocompleteInput from "./AutocompleteInput.svelte";
  import Icon from "./Icon.svelte";
  import Modal from "./Modal.svelte";
  import QuantityStepper from "./QuantityStepper.svelte";

  interface Props {
    item?: StockItem | null;
    onclose: () => void;
    onsaved: (messageKey: "itemModalAddedToast" | "itemModalSavedToast") => void;
  }

  let { item = null, onclose, onsaved }: Props = $props();
  const isEdit = $derived(Boolean(item));

  let name = $state(untrack(() => item?.name ?? ""));
  let category = $state(untrack(() => item?.category_name ?? ""));
  let initialQuantity = $state(1);
  let imageSourcePath = $state<string | null>(null);
  let removeImage = $state(false);
  let imagePreview = $state<string | null>(null);
  let imageError = $state("");
  let errName = $state("");
  let errCategory = $state("");
  let submitError = $state("");
  let saving = $state(false);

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
    imagePreview = null;
    imageSourcePath = null;
    removeImage = Boolean(item?.image_file);
    imageError = "";
  }

  async function save() {
    errName = "";
    errCategory = "";
    submitError = "";
    const displayName = name.trim().split(/\s+/).join(" ");
    const displayCategory = category.trim().split(/\s+/).join(" ");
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
    if (!isEdit) {
      if (
        !Number.isInteger(initialQuantity) ||
        initialQuantity < 0 ||
        initialQuantity > 999999
      ) {
        quantityInvalid = true;
      }
    }
    if (errName || errCategory || quantityInvalid) {
      return;
    }
    saving = true;
    try {
      if (item) {
        await updateItem(item.id, {
          name: displayName,
          category_name: displayCategory,
          image_source_path: imageSourcePath,
          remove_image: removeImage,
        });
        onsaved("itemModalSavedToast");
      } else {
        await createItem({
          name: displayName,
          category_name: displayCategory,
          initial_quantity: initialQuantity,
          image_source_path: imageSourcePath,
        });
        onsaved("itemModalAddedToast");
      }
    } catch (err) {
      submitError = err instanceof Error ? err.message : String(err);
    } finally {
      saving = false;
    }
  }
</script>

<Modal
  title={isEdit ? t("itemModalEditTitle") : t("itemModalAddTitle")}
  width={720}
  {onclose}
  closeDisabled={saving}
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
      <input
        id="item-name"
        class="input"
        class:invalid={Boolean(errName)}
        type="text"
        maxlength="250"
        bind:value={name}
        aria-invalid={Boolean(errName)}
      />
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
        fetchSuggestions={(query) => searchDictionary("category", query)}
      />
      <p class="field-hint">{t("itemModalCategoryHint")}</p>
      {#if errCategory}
        <p class="field-error" role="alert">{errCategory}</p>
      {/if}
    </div>

    <div class="field">
      <span class="field-label">{t("itemModalImage")}</span>
      <div class="image-picker">
        <div class="image-preview">
          {#if imagePreview}
            <img src={imagePreview} alt={t("itemModalImageAlt")} />
          {:else}
            <div class="image-placeholder" role="img" aria-label={t("itemModalPlaceholderAlt")}>
              <Icon name="image" size={28} />
            </div>
          {/if}
        </div>
        <div class="image-actions">
          <button type="button" class="btn btn-secondary btn-small" onclick={() => void chooseImage()}>
            {(item?.image_file && !removeImage) || imagePreview
              ? t("itemModalReplaceImage")
              : t("itemModalChooseImage")}
          </button>
          {#if imagePreview || imageSourcePath}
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

    {#if isEdit && item}
      <div class="field">
        <span class="field-label">{t("itemModalCurrentStock")}</span>
        <div class="readonly-stock">
          <strong>{item.current_balance}</strong> {t("commonPcs")}
        </div>
      </div>
    {:else}
      <div class="field">
        <span class="field-label">{t("itemModalInitialQty")}</span>
        <QuantityStepper
          bind:value={initialQuantity}
          min={0}
          max={999999}
          label={t("itemModalInitialQty")}
          invalidMessage={t("itemModalQuantityInvalid")}
        />
      </div>
    {/if}

    {#if submitError}
      <p class="form-error span-2" role="alert">{submitError}</p>
    {/if}

    <footer class="modal-footer span-2">
      <button
        type="button"
        class="btn btn-secondary"
        disabled={saving}
        onclick={() => onclose()}
      >
        {t("commonCancel")}
      </button>
      <button type="submit" class="btn btn-primary" disabled={saving}>
        {saving ? t("commonSaving") : t("commonSave")}
      </button>
    </footer>
  </form>
</Modal>
