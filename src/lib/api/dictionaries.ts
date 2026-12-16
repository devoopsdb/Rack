import { call } from "./client";
import type {
  DictKind,
  DictionaryRow,
  ItemSuggestion,
  RecipientSuggestion,
  SupplierSuggestion,
} from "./types";

export function searchDictionary(kind: DictKind, query: string): Promise<string[]> {
  return call<string[]>("search_dictionary", { kind, query });
}

export function searchItems(query: string): Promise<ItemSuggestion[]> {
  return call<ItemSuggestion[]>("search_items", { query });
}

export function searchRecipients(query: string): Promise<RecipientSuggestion[]> {
  return call<RecipientSuggestion[]>("search_recipients", { query });
}

export function searchSuppliers(query: string): Promise<SupplierSuggestion[]> {
  return call<SupplierSuggestion[]>("search_suppliers", { query });
}

export function searchPositions(query: string): Promise<string[]> {
  return call<string[]>("search_positions", { query });
}

export function listDictionary(kind: DictKind): Promise<DictionaryRow[]> {
  return call<DictionaryRow[]>("list_dictionary", { kind });
}

export function renameDictionaryEntry(
  kind: DictKind,
  id: number,
  name: string,
): Promise<DictionaryRow> {
  return call<DictionaryRow>("rename_dictionary_entry", { kind, id, name });
}

export function deleteDictionaryEntry(kind: DictKind, id: number): Promise<null> {
  return call<null>("delete_dictionary_entry", { kind, id });
}
