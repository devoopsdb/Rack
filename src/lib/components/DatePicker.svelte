<script lang="ts">
  import { MONTH_KEYS, WEEKDAY_KEYS } from "../i18n/calendar";
  import { t } from "../i18n/index.svelte";
  import { anchoredPopover } from "../popover";
  import {
    formatDisplayDate,
    isValidDateIso,
    parseDisplayDate,
    todayIso,
  } from "../dates";
  import Icon from "./Icon.svelte";

  interface Props {
    id?: string;
    value?: string;
    error?: string;
    label?: string;
    placeholder?: string;
    required?: boolean;
    allowFuture?: boolean;
    allowClear?: boolean;
  }

  let {
    id = `date-${Math.random().toString(36).slice(2)}`,
    value = $bindable(""),
    error = $bindable(""),
    label = "",
    placeholder = "DD.MM.YYYY",
    required = false,
    allowFuture = false,
    allowClear = true,
  }: Props = $props();

  let display = $state(formatDisplayDate(value));
  let errorKind = $state<"required" | "invalid" | "future" | null>(null);
  let open = $state(false);
  let root = $state<HTMLDivElement | null>(null);
  let anchorEl = $state<HTMLDivElement | null>(null);
  let viewYear = $state(new Date().getFullYear());
  let viewMonth = $state(new Date().getMonth());

  $effect(() => {
    display = formatDisplayDate(value);
    errorKind = null;
  });

  function errorText(kind: "required" | "invalid" | "future" | null): string {
    if (kind === "required") {
      return t("dateRequired");
    }
    if (kind === "invalid") {
      return t("dateInvalid");
    }
    if (kind === "future") {
      return t("dateFuture");
    }
    return "";
  }

  $effect(() => {
    error = errorText(errorKind);
  });

  $effect(() => {
    if (!open || !root) {
      return;
    }
    const handler = (event: MouseEvent) => {
      if (root && !root.contains(event.target as Node)) {
        open = false;
      }
    };
    document.addEventListener("mousedown", handler);
    return () => document.removeEventListener("mousedown", handler);
  });

  const cells = $derived.by(() => {
    const first = new Date(viewYear, viewMonth, 1);
    const offset = (first.getDay() + 6) % 7;
    const count = new Date(viewYear, viewMonth + 1, 0).getDate();
    const result: Array<string | null> = Array(offset).fill(null);
    for (let day = 1; day <= count; day += 1) {
      const iso = `${String(viewYear).padStart(4, "0")}-${String(viewMonth + 1).padStart(2, "0")}-${String(day).padStart(2, "0")}`;
      result.push(iso);
    }
    return result;
  });

  const monthTitle = $derived(`${t(MONTH_KEYS[viewMonth])} ${viewYear}`);

  function handleInput(event: Event) {
    const target = event.currentTarget as HTMLInputElement;
    display = target.value;
    const trimmed = display.trim();
    if (trimmed === "") {
      value = "";
      errorKind = required ? "required" : null;
      return;
    }
    const iso = parseDisplayDate(trimmed);
    if (!iso) {
      errorKind = "invalid";
      return;
    }
    if (!allowFuture && iso > todayIso()) {
      errorKind = "future";
      return;
    }
    value = iso;
    errorKind = null;
  }

  function openPicker() {
    const base = isValidDateIso(value) ? value : todayIso();
    const [year, month] = base.split("-").map(Number);
    viewYear = year;
    viewMonth = month - 1;
    open = !open;
  }

  function selectDay(iso: string) {
    if (!allowFuture && iso > todayIso()) {
      return;
    }
    value = iso;
    errorKind = null;
    open = false;
  }

  function moveMonth(delta: number) {
    const date = new Date(viewYear, viewMonth + delta, 1);
    viewYear = date.getFullYear();
    viewMonth = date.getMonth();
  }

  function clear() {
    value = "";
    display = "";
    errorKind = null;
    open = false;
  }

  function onWindowKeydown(event: KeyboardEvent) {
    if (event.key === "Escape" && open) {
      event.stopPropagation();
      open = false;
    }
  }
</script>

<svelte:window onkeydowncapture={onWindowKeydown} />

<div class="date-field" bind:this={root}>
  <div class="date-input-row" bind:this={anchorEl}>
    <input
      {id}
      class="input"
      type="text"
      aria-label={label || t("fieldDate")}
      aria-invalid={Boolean(error)}
      {placeholder}
      value={display}
      oninput={handleInput}
    />
    <button
      type="button"
      class="icon-btn date-toggle"
      aria-label={t("datePickerLabel")}
      aria-expanded={open}
      onclick={openPicker}
    >
      <Icon name="calendar" size={18} />
    </button>
    {#if allowClear && value}
      <button
        type="button"
        class="icon-btn"
        aria-label={t("dateClear")}
        onclick={clear}
      >
        <Icon name="x" size={16} />
      </button>
    {/if}
  </div>
  {#if open}
    <div
      class="date-popover"
      role="dialog"
      aria-label={t("datePickerLabel")}
      use:anchoredPopover={{ anchor: anchorEl }}
    >
      <div class="date-popover-header">
        <button
          type="button"
          class="icon-btn"
          aria-label={t("datePrevMonth")}
          onclick={() => moveMonth(-1)}
        >
          <Icon name="arrowLeft" size={16} />
        </button>
        <strong>{monthTitle}</strong>
        <button
          type="button"
          class="icon-btn"
          aria-label={t("dateNextMonth")}
          onclick={() => moveMonth(1)}
        >
          <Icon name="arrowRight" size={16} />
        </button>
      </div>
      <div class="date-grid">
        {#each WEEKDAY_KEYS as key (key)}
          <span class="date-weekday">{t(key)}</span>
        {/each}
        {#each cells as iso, index (index)}
          {#if iso}
            <button
              type="button"
              class="date-cell"
              class:selected={iso === value}
              class:today={iso === todayIso()}
              disabled={!allowFuture && iso > todayIso()}
              onclick={() => selectDay(iso)}
            >
              {Number(iso.slice(8, 10))}
            </button>
          {:else}
            <span></span>
          {/if}
        {/each}
      </div>
    </div>
  {/if}
  {#if error}
    <p class="field-error" role="alert">{error}</p>
  {/if}
</div>
