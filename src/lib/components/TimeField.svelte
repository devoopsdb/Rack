<script lang="ts">
  import { t } from "../i18n/index.svelte";
  import { anchoredPopover } from "../popover";
  import { maskTimeDigits, parseTimeHm } from "../dates";
  import Icon from "./Icon.svelte";

  interface Props {
    id?: string;
    value?: string;
    error?: string;
    label?: string;
    required?: boolean;
  }

  let {
    id = `time-${Math.random().toString(36).slice(2)}`,
    value = $bindable(""),
    error = $bindable(""),
    label = "",
    required = false,
  }: Props = $props();

  let display = $state(value);
  let errorKind = $state<"required" | "invalid" | null>(null);
  let open = $state(false);
  let root = $state<HTMLDivElement | null>(null);
  let anchorEl = $state<HTMLDivElement | null>(null);
  const hours = Array.from({ length: 24 }, (_, index) => String(index).padStart(2, "0"));
  const minutes = Array.from({ length: 60 }, (_, index) => String(index).padStart(2, "0"));

  $effect(() => {
    display = value;
  });

  function errorText(kind: "required" | "invalid" | null): string {
    if (kind === "required") {
      return t("timeRequired");
    }
    if (kind === "invalid") {
      return t("timeInvalid");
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

  $effect(() => {
    if (open && typeof document !== "undefined") {
      const hour = value.slice(0, 2) || "00";
      const minute = value.slice(3, 5) || "00";
      document.getElementById(`${id}-hour-${hour}`)?.scrollIntoView?.({ block: "nearest" });
      document.getElementById(`${id}-minute-${minute}`)?.scrollIntoView?.({ block: "nearest" });
    }
  });

  function handleInput(event: Event) {
    const target = event.currentTarget as HTMLInputElement;
    const masked = maskTimeDigits(target.value);
    display = masked;
    if (parseTimeHm(masked)) {
      value = masked;
      errorKind = null;
    } else if (masked.length >= 5) {
      errorKind = "invalid";
    } else {
      errorKind = null;
    }
  }

  function handleBlur() {
    if (display.trim() === "") {
      errorKind = required ? "required" : null;
      if (!required) {
        value = "";
      }
      return;
    }
    const parsed = parseTimeHm(display);
    if (!parsed) {
      errorKind = "invalid";
      return;
    }
    value = parsed;
    display = parsed;
    errorKind = null;
  }

  function setPart(kind: "hour" | "minute", part: string) {
    const currentHour = parseTimeHm(display)?.slice(0, 2) ?? value.slice(0, 2) ?? "00";
    const currentMinute = parseTimeHm(display)?.slice(3, 5) ?? value.slice(3, 5) ?? "00";
    const hour = kind === "hour" ? part : currentHour || "00";
    const minute = kind === "minute" ? part : currentMinute || "00";
    value = `${hour}:${minute}`;
    display = value;
    errorKind = null;
  }

  function onWindowKeydown(event: KeyboardEvent) {
    if (event.key === "Escape" && open) {
      event.stopPropagation();
      open = false;
    }
  }
</script>

<svelte:window onkeydowncapture={onWindowKeydown} />

<div class="time-field" bind:this={root}>
  <div class="date-input-row" bind:this={anchorEl}>
    <input
      {id}
      class="input"
      type="text"
      inputmode="numeric"
      aria-label={label || t("fieldTime")}
      aria-invalid={Boolean(error)}
      placeholder="HH:mm"
      value={display}
      oninput={handleInput}
      onblur={handleBlur}
    />
    <button
      type="button"
      class="icon-btn date-toggle"
      aria-label={t("timePickerLabel")}
      aria-expanded={open}
      onclick={() => (open = !open)}
    >
      <Icon name="clock" size={18} />
    </button>
  </div>
  {#if open}
    <div
      class="time-popover"
      role="dialog"
      aria-label={t("timePickerLabel")}
      use:anchoredPopover={{ anchor: anchorEl }}
    >
      <div class="time-column" aria-label={t("timeHours")}>
        {#each hours as hour (hour)}
          <button
            type="button"
            id={`${id}-hour-${hour}`}
            class="time-option"
            class:selected={value.slice(0, 2) === hour}
            onclick={() => setPart("hour", hour)}
          >
            {hour}
          </button>
        {/each}
      </div>
      <div class="time-column" aria-label={t("timeMinutes")}>
        {#each minutes as minute (minute)}
          <button
            type="button"
            id={`${id}-minute-${minute}`}
            class="time-option"
            class:selected={value.slice(3, 5) === minute}
            onclick={() => setPart("minute", minute)}
          >
            {minute}
          </button>
        {/each}
      </div>
    </div>
  {/if}
  {#if error}
    <p class="field-error" role="alert">{error}</p>
  {/if}
</div>
