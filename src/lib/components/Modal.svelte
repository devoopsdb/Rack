<script lang="ts">
  import type { Snippet } from "svelte";
  import { onMount } from "svelte";
  import { t } from "../i18n/index.svelte";
  import Icon from "./Icon.svelte";
  import { isTopModal, popModal, pushModal } from "./modalStack";

  interface Props {
    title: string;
    subtitle?: string;
    width?: number;
    initialFocus?: string;
    onclose: () => void;
    closeDisabled?: boolean;
    footer?: Snippet;
    children: Snippet;
  }

  let {
    title,
    subtitle = "",
    width = 720,
    initialFocus = "",
    onclose,
    closeDisabled = false,
    footer,
    children,
  }: Props = $props();

  const id = `modal-${Math.random().toString(36).slice(2)}`;
  const titleId = `${id}-title`;
  let dialogEl = $state<HTMLDivElement | null>(null);
  let previousFocus: HTMLElement | null = null;

  function focusables(root: HTMLElement | null = dialogEl): HTMLElement[] {
    if (!root) {
      return [];
    }
    return Array.from(
      root.querySelectorAll<HTMLElement>(
        'button:not([disabled]), [href], input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])',
      ),
    ).filter((el) => !el.hasAttribute("hidden"));
  }

  onMount(() => {
    previousFocus = document.activeElement as HTMLElement | null;
    pushModal(id);
    const body = dialogEl?.querySelector<HTMLElement>(".modal-body") ?? null;
    const preferred = initialFocus
      ? dialogEl?.querySelector<HTMLElement>(initialFocus) ?? null
      : null;
    const target = preferred ?? focusables(body)[0] ?? dialogEl;
    target?.focus();
    return () => {
      popModal(id);
      if (previousFocus && typeof previousFocus.focus === "function") {
        previousFocus.focus();
      }
    };
  });

  function onKeydown(event: KeyboardEvent) {
    if (!isTopModal(id)) {
      return;
    }
    if (event.key === "Escape") {
      if (!closeDisabled) {
        event.preventDefault();
        event.stopPropagation();
        onclose();
      }
      return;
    }
    if (event.key === "Tab") {
      const items = focusables();
      if (items.length === 0) {
        event.preventDefault();
        dialogEl?.focus();
        return;
      }
      const first = items[0];
      const last = items[items.length - 1];
      const active = document.activeElement as HTMLElement | null;
      if (event.shiftKey && (active === first || active === dialogEl)) {
        event.preventDefault();
        last.focus();
      } else if (!event.shiftKey && active === last) {
        event.preventDefault();
        first.focus();
      }
    }
  }
</script>

<svelte:window onkeydown={onKeydown} />

<div
  class="modal-overlay"
  role="presentation"
  onclick={(event) => {
    if (event.target === event.currentTarget && !closeDisabled) {
      onclose();
    }
  }}
>
  <div
    class="modal-card"
    role="dialog"
    aria-modal="true"
    aria-labelledby={titleId}
    tabindex="-1"
    style={`max-width:${width}px`}
    bind:this={dialogEl}
  >
    <header class="modal-header">
      <div>
        <h2 id={titleId}>{title}</h2>
        {#if subtitle}
          <p class="modal-subtitle">{subtitle}</p>
        {/if}
      </div>
      <button
        type="button"
        class="icon-btn"
        aria-label={t("commonCloseDialog")}
        disabled={closeDisabled}
        onclick={() => onclose()}
      >
        <Icon name="x" size={18} />
      </button>
    </header>
    <div class="modal-body">
      {@render children()}
    </div>
    {#if footer}
      {@render footer()}
    {/if}
  </div>
</div>
