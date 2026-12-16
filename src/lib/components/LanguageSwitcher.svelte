<script lang="ts">
  import { t, type Locale } from "../i18n/index.svelte";

  interface Props {
    locale: Locale;
    onchange: (locale: Locale) => Promise<void> | void;
  }

  let { locale, onchange }: Props = $props();
  const locales: Array<{ code: Locale; label: string }> = [
    { code: "az", label: "AZ" },
    { code: "ru", label: "RU" },
    { code: "en", label: "EN" },
  ];
  let pending = $state(false);

  async function choose(code: Locale) {
    if (pending || code === locale) {
      return;
    }
    pending = true;
    try {
      await onchange(code);
    } finally {
      pending = false;
    }
  }

  function focusOption(event: KeyboardEvent, index: number) {
    const group = (event.currentTarget as HTMLElement).parentElement;
    const buttons = group?.querySelectorAll<HTMLButtonElement>('[role="radio"]');
    buttons?.[index]?.focus();
  }

  function onKeydown(event: KeyboardEvent, index: number) {
    if (event.key === "ArrowRight" || event.key === "ArrowDown") {
      event.preventDefault();
      const nextIndex = (index + 1) % locales.length;
      focusOption(event, nextIndex);
      void choose(locales[nextIndex].code);
    } else if (event.key === "ArrowLeft" || event.key === "ArrowUp") {
      event.preventDefault();
      const prevIndex = (index - 1 + locales.length) % locales.length;
      focusOption(event, prevIndex);
      void choose(locales[prevIndex].code);
    }
  }
</script>

<div class="language-switcher" role="radiogroup" aria-label={t("languageLabel")}>
  {#each locales as item, index (item.code)}
    <button
      type="button"
      role="radio"
      class="language-option"
      class:active={locale === item.code}
      aria-checked={locale === item.code}
      tabindex={locale === item.code ? 0 : -1}
      disabled={pending}
      onclick={() => void choose(item.code)}
      onkeydown={(event) => onKeydown(event, index)}
    >
      {item.label}
    </button>
  {/each}
</div>
