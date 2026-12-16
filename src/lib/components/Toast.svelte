<script lang="ts">
  import { t } from "../i18n/index.svelte";
  import Icon from "./Icon.svelte";

  export interface ToastMessage {
    id: number;
    message: string;
    kind: "success" | "error";
  }

  interface Props {
    toast: ToastMessage | null;
    onclose: () => void;
  }

  let { toast, onclose }: Props = $props();
</script>

{#if toast}
  <div class="toast" class:error={toast.kind === "error"} role="status">
    <span class="toast-dot"></span>
    <span class="toast-text">{toast.message}</span>
    <button type="button" class="toast-close" aria-label={t("toastClose")} onclick={onclose}>
      <Icon name="x" size={14} />
    </button>
  </div>
{/if}
