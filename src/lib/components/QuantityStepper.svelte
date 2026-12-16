<script lang="ts">
  import Icon from "./Icon.svelte";

  interface Props {
    value?: number;
    min: number;
    max: number;
    label: string;
    invalidMessage?: string;
    disabled?: boolean;
  }

  let {
    value = $bindable(1),
    min,
    max,
    label,
    invalidMessage = "",
    disabled = false,
  }: Props = $props();

  let text = $state(String(value));
  let error = $state("");

  function commit(raw: string) {
    text = raw;
    if (!/^\d+$/.test(raw.trim())) {
      value = Number.NaN;
      error = invalidMessage;
      return;
    }
    const parsed = Number(raw);
    if (!Number.isInteger(parsed) || parsed < min || parsed > max) {
      value = Number.NaN;
      error = invalidMessage;
      return;
    }
    value = parsed;
    error = "";
  }

  function step(delta: number) {
    const current = Number.isInteger(value) ? value : min;
    const next = Math.min(max, Math.max(min, current + delta));
    value = next;
    text = String(next);
    error = "";
  }
</script>

<div class="stepper-wrap">
  <div class="stepper" class:invalid={Boolean(error)}>
    <button
      type="button"
      class="stepper-btn"
      aria-label={`${label} −`}
      disabled={disabled || (Number.isInteger(value) ? value <= min : false)}
      onclick={() => step(-1)}
    >
      <Icon name="minus" size={16} />
    </button>
    <input
      class="stepper-input"
      type="text"
      inputmode="numeric"
      aria-label={label}
      aria-invalid={Boolean(error)}
      disabled={disabled}
      value={text}
      oninput={(event) => commit(event.currentTarget.value)}
      onblur={() => {
        if (Number.isInteger(value)) {
          text = String(value);
        }
      }}
    />
    <button
      type="button"
      class="stepper-btn"
      aria-label={`${label} +`}
      disabled={disabled || (Number.isInteger(value) ? value >= max : false)}
      onclick={() => step(1)}
    >
      <Icon name="plus" size={16} />
    </button>
  </div>
  {#if error}
    <p class="field-error" role="alert">{error}</p>
  {/if}
</div>
