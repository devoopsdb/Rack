<script lang="ts">
  import { previewImage } from "../api/stock";
  import { t } from "../i18n/index.svelte";
  import Icon from "./Icon.svelte";

  interface Props {
    imageFile: string | null;
    size?: number;
    name?: string;
  }

  let { imageFile, size = 42, name = "" }: Props = $props();
  let preview = $state<string | null>(null);

  $effect(() => {
    const file = imageFile;
    let cancelled = false;
    if (!file) {
      preview = null;
      return;
    }
    void previewImage(file)
      .then((url) => {
        if (!cancelled) {
          preview = url;
        }
      })
      .catch(() => {
        if (!cancelled) {
          preview = null;
        }
      });
    return () => {
      cancelled = true;
    };
  });
</script>

<div class="item-thumb" style={`width:${size}px;height:${size}px`}>
  {#if preview}
    <img src={preview} alt={name || t("itemModalImageAlt")} />
  {:else}
    <div class="item-thumb-placeholder" role="img" aria-label={name || t("itemModalPlaceholderAlt")}>
      <Icon name="package" size={Math.max(16, Math.round(size * 0.45))} />
    </div>
  {/if}
</div>
