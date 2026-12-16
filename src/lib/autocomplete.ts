export interface AutocompleteOption {
  value: string;
  label?: string;
  hint?: string;
  meta?: unknown;
}

export function toAutocompleteOptions(
  options: Array<string | AutocompleteOption>,
): AutocompleteOption[] {
  return options.map((option) =>
    typeof option === "string" ? { value: option } : option,
  );
}
