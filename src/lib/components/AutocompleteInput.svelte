<script lang="ts">
  interface Props {
    id?: string;
    value?: string;
    placeholder?: string;
    ariaLabel?: string;
    invalid?: boolean;
    fetchSuggestions: (query: string) => Promise<string[]>;
    debounceMs?: number;
  }

  let {
    id = `autocomplete-${Math.random().toString(36).slice(2)}`,
    value = $bindable(""),
    placeholder = "",
    ariaLabel = "",
    invalid = false,
    fetchSuggestions,
    debounceMs = 250,
  }: Props = $props();

  const listId = $derived(`${id}-list`);
  let suggestions = $state<string[]>([]);
  let open = $state(false);
  let activeIndex = $state(-1);
  let error = $state("");
  let root = $state<HTMLDivElement | null>(null);
  let requestId = 0;
  let timer: ReturnType<typeof setTimeout> | null = null;

  function schedule(query: string) {
    if (timer) {
      clearTimeout(timer);
    }
    timer = setTimeout(() => {
      void load(query);
    }, debounceMs);
  }

  async function load(query: string) {
    const current = ++requestId;
    try {
      const result = await fetchSuggestions(query);
      if (current !== requestId) {
        return;
      }
      suggestions = result;
      open = result.length > 0;
      activeIndex = result.length > 0 ? 0 : -1;
      error = "";
    } catch (err) {
      if (current !== requestId) {
        return;
      }
      suggestions = [];
      open = false;
      activeIndex = -1;
      error = err instanceof Error ? err.message : String(err);
    }
  }

  function choose(option: string) {
    value = option;
    suggestions = [];
    open = false;
    activeIndex = -1;
    error = "";
  }

  function onInput(event: Event) {
    const target = event.currentTarget as HTMLInputElement;
    value = target.value;
    error = "";
    schedule(value);
  }

  function onKeydown(event: KeyboardEvent) {
    if (event.key === "ArrowDown") {
      event.preventDefault();
      if (!open && suggestions.length > 0) {
        open = true;
      }
      if (suggestions.length > 0) {
        activeIndex = (activeIndex + 1) % suggestions.length;
      }
      return;
    }
    if (event.key === "ArrowUp") {
      event.preventDefault();
      if (suggestions.length > 0) {
        activeIndex = (activeIndex - 1 + suggestions.length) % suggestions.length;
      }
      return;
    }
    if (event.key === "Enter" && open && activeIndex >= 0) {
      event.preventDefault();
      choose(suggestions[activeIndex]);
      return;
    }
    if (event.key === "Escape") {
      if (open) {
        event.stopPropagation();
      }
      open = false;
      return;
    }
    if (event.key === "Tab") {
      open = false;
    }
  }

  $effect(() => {
    if (open && activeIndex >= 0 && typeof document !== "undefined") {
      const el = document.getElementById(`${listId}-${activeIndex}`);
      el?.scrollIntoView?.({ block: "nearest" });
    }
  });

  $effect(() => {
    if (!open || !root || typeof document === "undefined") {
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
</script>

<div class="autocomplete" bind:this={root}>
  <input
    {id}
    class="input"
    type="text"
    role="combobox"
    autocomplete="off"
    aria-label={ariaLabel}
    aria-autocomplete="list"
    aria-expanded={open}
    aria-controls={listId}
    aria-activedescendant={open && activeIndex >= 0 ? `${listId}-${activeIndex}` : undefined}
    aria-invalid={invalid || Boolean(error)}
    {placeholder}
    {value}
    oninput={onInput}
    onkeydown={onKeydown}
  />
  {#if open && suggestions.length > 0}
    <ul class="autocomplete-list" id={listId} role="listbox">
      {#each suggestions as option, index (option)}
        <li
          id={`${listId}-${index}`}
          role="option"
          aria-selected={index === activeIndex}
          class:active={index === activeIndex}
          onmousedown={(event) => {
            event.preventDefault();
            choose(option);
          }}
        >
          {option}
        </li>
      {/each}
    </ul>
  {/if}
  {#if error}
    <p class="field-error" role="alert">{error}</p>
  {/if}
</div>
