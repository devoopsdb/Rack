<script lang="ts">
  import type { AutocompleteOption } from "../autocomplete";
  import { toAutocompleteOptions } from "../autocomplete";
  import { anchoredPopover } from "../popover";
  import { foldKey } from "../sort";

  interface Props {
    id?: string;
    value?: string;
    placeholder?: string;
    ariaLabel?: string;
    invalid?: boolean;
    fetchSuggestions?: (query: string) => Promise<string[]>;
    fetchOptions?: (query: string) => Promise<AutocompleteOption[]>;
    onSelect?: (option: AutocompleteOption) => void;
    onExactMatchChange?: (option: AutocompleteOption | null) => void;
    onPendingChange?: (pending: boolean) => void;
    loadingText?: string;
    emptyText?: string;
    debounceMs?: number;
  }

  let {
    id = `autocomplete-${Math.random().toString(36).slice(2)}`,
    value = $bindable(""),
    placeholder = "",
    ariaLabel = "",
    invalid = false,
    fetchSuggestions,
    fetchOptions,
    onSelect,
    onExactMatchChange,
    onPendingChange,
    loadingText = "",
    emptyText = "",
    debounceMs = 250,
  }: Props = $props();

  const listId = $derived(`${id}-list`);
  let options = $state<AutocompleteOption[]>([]);
  let open = $state(false);
  let loading = $state(false);
  let activeIndex = $state(-1);
  let error = $state("");
  let root = $state<HTMLDivElement | null>(null);
  let requestId = 0;
  let timer: ReturnType<typeof setTimeout> | null = null;
  let lastQuery = $state("");

  async function fetchRaw(query: string): Promise<AutocompleteOption[]> {
    if (fetchOptions) {
      return fetchOptions(query);
    }
    if (fetchSuggestions) {
      return toAutocompleteOptions(await fetchSuggestions(query));
    }
    return [];
  }

  async function load(query: string) {
    const current = ++requestId;
    loading = true;
    onPendingChange?.(true);
    try {
      const result = await fetchRaw(query);
      if (current !== requestId) {
        return;
      }
      options = result;
      loading = false;
      open = result.length > 0 || query.trim().length > 0;
      activeIndex = result.length > 0 ? 0 : -1;
      error = "";
      const exact =
        result.find((option) => foldKey(option.value) === foldKey(query)) ?? null;
      onExactMatchChange?.(query.trim().length > 0 ? exact : null);
      onPendingChange?.(false);
    } catch (err) {
      if (current !== requestId) {
        return;
      }
      options = [];
      loading = false;
      open = false;
      activeIndex = -1;
      error = err instanceof Error ? err.message : String(err);
      onExactMatchChange?.(null);
      onPendingChange?.(false);
    }
  }

  function schedule(query: string) {
    if (timer) {
      clearTimeout(timer);
      timer = null;
    }
    requestId += 1;
    lastQuery = query;
    options = [];
    activeIndex = -1;
    loading = true;
    open = true;
    onPendingChange?.(true);
    timer = setTimeout(() => {
      timer = null;
      void load(query);
    }, debounceMs);
  }

  function triggerLoad(query: string) {
    if (timer) {
      clearTimeout(timer);
      timer = null;
    }
    lastQuery = query;
    options = [];
    activeIndex = -1;
    loading = true;
    open = true;
    void load(query);
  }

  function choose(option: AutocompleteOption) {
    if (timer) {
      clearTimeout(timer);
      timer = null;
    }
    requestId += 1;
    value = option.value;
    options = [];
    open = false;
    loading = false;
    activeIndex = -1;
    error = "";
    onPendingChange?.(false);
    onSelect?.(option);
  }

  function onInput(event: Event) {
    const target = event.currentTarget as HTMLInputElement;
    value = target.value;
    lastQuery = value;
    error = "";
    schedule(value);
  }

  function onFocus() {
    lastQuery = value;
    triggerLoad(value);
  }

  function onClick() {
    if (!open && !loading) {
      lastQuery = value;
      triggerLoad(value);
    }
  }

  function onKeydown(event: KeyboardEvent) {
    if (event.key === "ArrowDown") {
      event.preventDefault();
      if (!open) {
        open = true;
      }
      if (options.length > 0) {
        activeIndex = (activeIndex + 1) % options.length;
      }
      return;
    }
    if (event.key === "ArrowUp") {
      event.preventDefault();
      if (options.length > 0) {
        activeIndex = (activeIndex - 1 + options.length) % options.length;
      }
      return;
    }
    if (event.key === "Enter" && open && activeIndex >= 0 && options[activeIndex]) {
      event.preventDefault();
      choose(options[activeIndex]);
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
    return () => {
      if (timer) {
        clearTimeout(timer);
        timer = null;
      }
      requestId += 1;
    };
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
    aria-busy={loading}
    {placeholder}
    {value}
    oninput={onInput}
    onfocus={onFocus}
    onclick={onClick}
    onkeydown={onKeydown}
  />
  {#if open}
    <ul
      class="autocomplete-list"
      id={listId}
      role="listbox"
      use:anchoredPopover={{ anchor: root, matchWidth: true }}
    >
      {#if loading && loadingText}
        <li class="autocomplete-status" role="status">{loadingText}</li>
      {:else if options.length > 0}
        {#each options as option, index (option.value)}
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
            <span>{option.label ?? option.value}</span>
            {#if option.hint}
              <span class="autocomplete-hint">{option.hint}</span>
            {/if}
          </li>
        {/each}
      {:else if emptyText && lastQuery.trim().length > 0}
        <li class="autocomplete-status" role="status">{emptyText}</li>
      {/if}
    </ul>
  {/if}
  {#if error}
    <p class="field-error" role="alert">{error}</p>
  {/if}
</div>
