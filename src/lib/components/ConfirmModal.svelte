<script lang="ts">
  import { t } from "../i18n/index.svelte";
  import Modal from "./Modal.svelte";

  interface Props {
    title: string;
    message: string;
    confirmLabel?: string;
    busy?: boolean;
    onconfirm: () => void | Promise<void>;
    oncancel: () => void;
  }

  let {
    title,
    message,
    confirmLabel = "",
    busy = false,
    onconfirm,
    oncancel,
  }: Props = $props();
</script>

{#snippet modalFooter()}
  <footer class="modal-footer">
    <button type="button" class="btn btn-secondary" disabled={busy} onclick={() => oncancel()}>
      {t("commonCancel")}
    </button>
    <button
      type="button"
      class="btn btn-danger"
      disabled={busy}
      onclick={() => void onconfirm()}
    >
      {confirmLabel || t("commonConfirm")}
    </button>
  </footer>
{/snippet}

<Modal
  title={title}
  width={540}
  onclose={oncancel}
  closeDisabled={busy}
  footer={modalFooter}
>
  <p class="confirm-message">{message}</p>
</Modal>
