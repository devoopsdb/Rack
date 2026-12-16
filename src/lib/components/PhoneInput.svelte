<script lang="ts">
  import { formatPhoneInput } from "../phone";

  interface Props {
    id?: string;
    value?: string;
    placeholder?: string;
    ariaLabel?: string;
    label?: string;
    invalid?: boolean;
    error?: string;
    disabled?: boolean;
    optionalLabel?: string;
  }

  let {
    id = `phone-${Math.random().toString(36).slice(2)}`,
    value = $bindable(""),
    placeholder = "+994 XX XXX XX XX",
    ariaLabel = "",
    label = "",
    invalid = false,
    error = "",
    disabled = false,
    optionalLabel = "",
  }: Props = $props();

  function onInput(event: Event) {
    const target = event.currentTarget as HTMLInputElement;
    value = formatPhoneInput(target.value);
    target.value = value;
  }
</script>

<div class="field">
  {#if label}
    <label for={id}>
      {label}
      {#if optionalLabel}
        <span class="optional-label">{optionalLabel}</span>
      {/if}
    </label>
  {/if}
  <input
    {id}
    class="input"
    class:invalid={invalid || Boolean(error)}
    type="tel"
    inputmode="tel"
    autocomplete="off"
    aria-label={ariaLabel || label}
    aria-invalid={invalid || Boolean(error)}
    {placeholder}
    {disabled}
    {value}
    oninput={onInput}
  />
  {#if error}
    <p class="field-error" role="alert">{error}</p>
  {/if}
</div>
